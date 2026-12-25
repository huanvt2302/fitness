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
    core.app_status(env!("CARGO_PKG_VERSION")).await.map_err(failed)
}

#[tauri::command]
pub async fn activity_list(
    core: State<'_, MobileCore>,
    request: ListActivitiesRequest,
) -> Reply<Page<ActivityDto>> {
    let account = core.signed_in().await.map_err(failed)?;
    account.storage.list_activities(&request).await.map_err(failed)
}
