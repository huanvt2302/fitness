use std::sync::{Arc, Mutex};

use fitness_contracts::{
    ActiveRun, ErrorCode, RecoveryChoice, RunRecoverRequest, RunRequest, RunStartRequest,
};
use fitness_mobile_core::{Account, CoreError, MobileCore, runs::RunCommand};
use tauri::{AppHandle, State, async_runtime::JoinHandle, ipc::Channel};
use tauri_plugin_android_platform::{AndroidPlatformExt, PermissionResult};

use crate::{
    commands::{Reply, failed},
    health_commands::platform_failed,
};

/// The task that sends progress to the current page.
#[derive(Default)]
pub struct Watcher(Mutex<Option<JoinHandle<()>>>);

#[tauri::command]
pub async fn run_current(core: State<'_, MobileCore>) -> Reply<Option<ActiveRun>> {
    match core.account() {
        Some(account) => Ok(account.runs.current().await),
        None => Ok(None),
    }
}

#[tauri::command]
pub async fn run_start(
    app: AppHandle,
    core: State<'_, MobileCore>,
    request: RunStartRequest,
) -> Reply<ActiveRun> {
    let account = core.signed_in().await.map_err(failed)?;
    ask_permissions(&app).await?;
    let run = account.runs.start(request.utc_offset_minutes).await.map_err(failed)?;
    if let Err(error) = app.android_platform().recording_start(&run.session_id.to_string()).await {
        // Without the service nothing would be recorded, so no empty run is left behind.
        account.runs.command(run.session_id, RunCommand::Discard).await.map_err(failed)?;
        return Err(platform_failed(error));
    }
    Ok(run)
}

#[tauri::command]
pub async fn run_pause(app: AppHandle, core: State<'_, MobileCore>, request: RunRequest) -> Reply<ActiveRun> {
    change(&app, &core, request, RunCommand::Pause).await
}

#[tauri::command]
pub async fn run_resume(
    app: AppHandle,
    core: State<'_, MobileCore>,
    request: RunRequest,
) -> Reply<ActiveRun> {
    change(&app, &core, request, RunCommand::Resume).await
}

#[tauri::command]
pub async fn run_finish(
    app: AppHandle,
    core: State<'_, MobileCore>,
    request: RunRequest,
) -> Reply<ActiveRun> {
    change(&app, &core, request, RunCommand::Finish).await
}

#[tauri::command]
pub async fn run_recover(
    app: AppHandle,
    core: State<'_, MobileCore>,
    request: RunRecoverRequest,
) -> Reply<ActiveRun> {
    if request.choice == RecoveryChoice::Resume {
        ask_permissions(&app).await?;
    }
    let run = open_account(&core)?.runs.recover(request.session_id, request.choice).await.map_err(failed)?;
    if request.choice == RecoveryChoice::Resume {
        app.android_platform().recording_start(&run.session_id.to_string()).await.map_err(platform_failed)?;
    }
    Ok(run)
}

/// Sends the current state, then each change, until the page is replaced.
#[tauri::command]
pub fn run_watch(
    core: State<'_, MobileCore>,
    watcher: State<'_, Watcher>,
    channel: Channel<Option<ActiveRun>>,
) {
    // Holds the account no longer than needed: it may be closed while the page still watches.
    let progress = core.account().map(|account| account.runs.subscribe());
    let task = tauri::async_runtime::spawn(async move {
        let Some(mut progress) = progress else {
            let _ = channel.send(None);
            return;
        };
        loop {
            let run = progress.borrow_and_update().clone();
            if channel.send(run).is_err() || progress.changed().await.is_err() {
                return;
            }
        }
    });
    let previous = watcher.0.lock().unwrap_or_else(|e| e.into_inner()).replace(task);
    if let Some(previous) = previous {
        previous.abort();
    }
}

async fn ask_permissions(app: &AppHandle) -> Reply<()> {
    let platform = app.android_platform();
    if platform.location_permission().await.map_err(platform_failed)? != PermissionResult::Granted {
        return Err(ErrorCode::PermissionDenied.into());
    }
    // Recording works without the notification being visible, so a refusal is accepted.
    platform.notification_permission().await.map_err(platform_failed)?;
    Ok(())
}

/// A run can still be open after the session of its owner ended.
fn open_account(core: &MobileCore) -> Reply<Arc<Account>> {
    core.account().ok_or_else(|| failed(CoreError::NotFound))
}

async fn change(
    app: &AppHandle,
    core: &MobileCore,
    request: RunRequest,
    command: RunCommand,
) -> Reply<ActiveRun> {
    let run = open_account(core)?.runs.command(request.session_id, command).await.map_err(failed)?;
    app.android_platform().recording_refresh().await.map_err(platform_failed)?;
    Ok(run)
}
