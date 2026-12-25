use std::sync::Once;

use fitness_contracts::{ActivityDto, AppStatus, IpcError, ListActivitiesRequest, Page};
use fitness_mobile_core::{CoreError, MobileCore};
use tauri::State;

pub(crate) type Reply<T> = Result<T, IpcError>;

pub(crate) fn failed(error: CoreError) -> IpcError {
    // The log gets the cause. The interface gets a code.
    eprintln!("command failed: {error}");
    error.into()
}

#[tauri::command]
pub async fn app_status(core: State<'_, MobileCore>) -> Reply<AppStatus> {
    static READY: Once = Once::new();
    let status = core.app_status(env!("CARGO_PKG_VERSION")).await.map_err(failed);
    // The first question of the interface. scripts/measure-app.sh waits for this line.
    READY.call_once(|| eprintln!("ready"));
    status
}

#[tauri::command]
pub async fn activity_list(
    core: State<'_, MobileCore>,
    request: ListActivitiesRequest,
) -> Reply<Page<ActivityDto>> {
    let account = core.signed_in().await.map_err(failed)?;
    account.storage.list_activities(&request).await.map_err(failed)
}
