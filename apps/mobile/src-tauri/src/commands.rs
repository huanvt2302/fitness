use fitness_contracts::{
    ActivityDto, AppStatus, CreateActivityRequest, IpcError, ListActivitiesRequest, Page, SessionState,
};
use fitness_domain::{DataSource, NewActivity};
use fitness_mobile_core::{Clock, CoreError, SystemClock};
use tauri::State;

use crate::core::Core;

pub(crate) type Reply<T> = Result<T, IpcError>;

pub(crate) fn failed(error: CoreError) -> IpcError {
    // The log gets the cause. The interface gets a code.
    eprintln!("command failed: {error}");
    error.into()
}

#[tauri::command]
pub async fn app_status(core: State<'_, &'static Core>) -> Reply<AppStatus> {
    Ok(AppStatus {
        app_version: env!("CARGO_PKG_VERSION").to_owned(),
        schema_version: core.storage.schema_version().await.map_err(failed)?,
        session: SessionState::SignedOut,
    })
}

#[tauri::command]
pub async fn activity_create(
    core: State<'_, &'static Core>,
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
    core.storage.create_activity(data, SystemClock.wall_ms()).await.map_err(failed)
}

#[tauri::command]
pub async fn activity_list(
    core: State<'_, &'static Core>,
    request: ListActivitiesRequest,
) -> Reply<Page<ActivityDto>> {
    core.storage.list_activities(&request).await.map_err(failed)
}
