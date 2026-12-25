//! Commands for the person's own file, deletion on this phone, and the list of problems.

use std::{
    panic,
    path::Path,
    sync::{Arc, Once},
};

use fitness_contracts::{
    DataCounts, DataOverview, ErrorCode, ExportPrepareRequest, ExportReady, ImportPreview, IpcError,
    PageProblemRequest, Problem,
};
use fitness_mobile_core::{
    Account, Clock, CoreError, MAX_ENTRIES, MAX_ENTRY_BYTES, MAX_TOTAL_BYTES, MobileCore, SystemClock,
    Unpacked, problems,
};
use tauri::{AppHandle, State};
use tauri_plugin_android_platform::{AndroidPlatformExt, PlatformError, TransferError, TransferLimits};

use crate::{
    android,
    commands::{Reply, failed},
    health_commands::platform_failed,
};

const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

#[tauri::command]
pub async fn data_overview(core: State<'_, MobileCore>) -> Reply<DataOverview> {
    core.signed_in().await.map_err(failed)?;
    core.data_overview().await.map_err(failed)
}

#[tauri::command]
pub async fn data_export_prepare(
    app: AppHandle,
    core: State<'_, MobileCore>,
    request: ExportPrepareRequest,
) -> Reply<ExportReady> {
    core.signed_in().await.map_err(failed)?;
    core.export_prepare(&android::now(&app).await, APP_VERSION, request).await.map_err(failed)
}

/// `false` when the person closed the dialog. The prepared file waits.
#[tauri::command]
pub async fn data_export_save(app: AppHandle, core: State<'_, MobileCore>) -> Reply<bool> {
    let (work, folder, name) = core.export_ready().await.map_err(failed)?;
    if !app.android_platform().transfer_save(&folder, &name).await.map_err(transfer_failed)? {
        return Ok(false);
    }
    core.export_saved(&android::now(&app).await, work).await.map_err(failed)?;
    Ok(true)
}

/// `None` when the person closed the dialog.
#[tauri::command]
pub async fn data_import_open(app: AppHandle, core: State<'_, MobileCore>) -> Reply<Option<ImportPreview>> {
    core.signed_in().await.map_err(failed)?;
    let (work, folder) = core.import_folder().await.map_err(failed)?;
    let limits = TransferLimits {
        // What is on the server is never restored from a file.
        skip: vec!["social/"],
        max_entries: MAX_ENTRIES,
        max_entry_bytes: MAX_ENTRY_BYTES,
        max_total_bytes: MAX_TOTAL_BYTES,
    };
    let entries = app.android_platform().transfer_open(&folder, &limits).await.map_err(transfer_failed)?;
    let Some(entries) = entries else { return Ok(None) };
    let files =
        entries.into_iter().map(|e| Unpacked { name: e.name, path: e.path, bytes: e.bytes }).collect();
    core.import_read(&android::now(&app).await, work, files).await.map(Some).map_err(failed)
}

#[tauri::command]
pub async fn data_import_apply(app: AppHandle, core: State<'_, MobileCore>) -> Reply<DataCounts> {
    let account = core.signed_in().await.map_err(failed)?;
    let added = core.import_apply(&android::now(&app).await).await.map_err(failed)?;
    plan_replaced(&app, &core, &account).await;
    Ok(added)
}

#[tauri::command]
pub fn data_transfer_cancel(core: State<'_, MobileCore>) {
    core.transfer_cancel();
}

#[tauri::command]
pub async fn data_delete_local(app: AppHandle, core: State<'_, MobileCore>) -> Reply<DataOverview> {
    let account = core.signed_in().await.map_err(failed)?;
    let left = core.data_delete_local().await.map_err(failed)?;
    android::hide_rest(&app, &account).await;
    plan_replaced(&app, &core, &account).await;
    Ok(left)
}

async fn plan_replaced(app: &AppHandle, core: &MobileCore, account: &Arc<Account>) {
    android::set_reminders(app, account).await;
    core.plan_changed();
}

fn transfer_failed(error: TransferError) -> IpcError {
    let of = |field, reason| fitness_domain::ValidationError { field, reason };
    match error {
        TransferError::Busy => failed(CoreError::Transfer("busy")),
        TransferError::StorageFull => failed(CoreError::Transfer("full")),
        TransferError::NotSaved => failed(CoreError::Transfer("notSaved")),
        TransferError::Unreadable => of("file", "damaged").into(),
        TransferError::TooLarge => of("file", "tooLarge").into(),
        TransferError::Platform(PlatformError::Unavailable) => {
            failed(CoreError::Unavailable("transfer", "noFiles"))
        }
        TransferError::Platform(error) => platform_failed(error),
    }
}

/// Opens the address that is part of the build, never one from the interface.
pub async fn policy_open(app: &AppHandle, core: &MobileCore) -> Reply<()> {
    let url = core.policy_url().ok_or(ErrorCode::NotFound)?;
    app.android_platform().policy_open(url).await.map_err(|error| match error {
        PlatformError::Unavailable => failed(CoreError::Unavailable("policy", "noBrowser")),
        error => platform_failed(error),
    })
}

// Problems. They need no sign-in.

#[tauri::command]
pub fn problem_list(core: State<'_, MobileCore>) -> Vec<Problem> {
    core.problems()
}

#[tauri::command]
pub fn problem_clear(core: State<'_, MobileCore>) -> Reply<()> {
    core.problems_clear().map_err(failed)
}

#[tauri::command]
pub fn problem_report(core: State<'_, MobileCore>, request: PageProblemRequest) {
    core.problem_from_page(APP_VERSION, &request.place);
}

/// Takes over what Kotlin and Android noted about the last end of the app.
pub async fn collect_problems(app: &AppHandle, core: &MobileCore) {
    let exit = app.android_platform().last_exit().await.unwrap_or_else(|error| {
        eprintln!("the last end of the app is unknown: {error}");
        None
    });
    core.problems_at_start(APP_VERSION, exit.as_ref().map(|exit| (exit.at_ms, &*exit.reason)));
}

/// Writes down the place of a panic, never its message, which could hold personal data.
pub fn watch_panics(dir: &Path) {
    static ONCE: Once = Once::new();
    let dir = dir.to_owned();
    ONCE.call_once(|| {
        let earlier = panic::take_hook();
        panic::set_hook(Box::new(move |info| {
            let place = info.location().map_or_else(|| "unknown".to_owned(), ToString::to_string);
            problems::write_panic(&dir, APP_VERSION, SystemClock.wall_ms(), &place);
            earlier(info);
        }));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_failure_has_its_own_text() {
        let pair = |error| {
            let error = transfer_failed(error);
            let field = error.fields.first().map(|f| format!("{}/{}", f.field, f.reason));
            (error.code, field.unwrap_or_default())
        };
        for (error, code, field) in [
            (TransferError::Busy, ErrorCode::Conflict, "transfer/busy"),
            (TransferError::StorageFull, ErrorCode::Storage, "transfer/full"),
            (TransferError::NotSaved, ErrorCode::Storage, "transfer/notSaved"),
            (TransferError::Unreadable, ErrorCode::Validation, "file/damaged"),
            (TransferError::TooLarge, ErrorCode::Validation, "file/tooLarge"),
            (
                TransferError::Platform(PlatformError::Unavailable),
                ErrorCode::CapabilityUnavailable,
                "transfer/noFiles",
            ),
        ] {
            assert_eq!(pair(error), (code, field.to_owned()));
        }
    }
}
