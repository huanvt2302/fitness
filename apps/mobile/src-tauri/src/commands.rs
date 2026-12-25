use fitness_contracts::{
    ActivityDto, AppStatus, CreateActivityRequest, IpcError, ListActivitiesRequest, Page,
};
use fitness_domain::{DataSource, NewActivity};
use fitness_mobile_core::{Clock, CoreError, MobileCore, SystemClock};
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
pub async fn activity_create(
    core: State<'_, MobileCore>,
    request: CreateActivityRequest,
) -> Reply<ActivityDto> {
    let data = NewActivity {
        activity_type: request.activity_type.into(),
        source: DataSource::Manual,
        title: request.title,
        started_at_ms: request.started_at_ms,
        ended_at_ms: request.ended_at_ms,
        utc_offset_minutes: request.utc_offset_minutes,
        active_ms: request.active_ms,
        distance_m: request.distance_m,
        avg_heart_rate_bpm: None,
        notes: request.notes,
    };
    let account = core.signed_in().await.map_err(failed)?;
    account.storage.create_activity(data, SystemClock.wall_ms()).await.map_err(failed)
}

#[tauri::command]
pub async fn activity_list(
    core: State<'_, MobileCore>,
    request: ListActivitiesRequest,
) -> Reply<Page<ActivityDto>> {
    let account = core.signed_in().await.map_err(failed)?;
    account.storage.list_activities(&request).await.map_err(failed)
}
