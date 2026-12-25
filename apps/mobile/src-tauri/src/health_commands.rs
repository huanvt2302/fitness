use fitness_contracts::{
    ActivityOrigin, ActivityOriginRequest, DailySteps, ErrorCode, HealthAvailability, HealthDataType,
    HealthDisconnectRequest, HealthPermissionRequest, HealthStatus, HealthStepsRequest, HealthSyncRequest,
    OverlapRequest, SyncResult,
};
use fitness_mobile_core::{Clock, CoreError, MobileCore, SystemClock, health, health::HealthError, overlap};
use serde::de::DeserializeOwned;
use tauri::{AppHandle, State, Wry};
use tauri_plugin_android_platform::{AndroidPlatformExt, HealthState, PlatformError};

use crate::{
    android,
    commands::{Reply, failed},
    health_source::{HealthConnect, health_error},
};

type Read = (HealthAvailability, Vec<HealthDataType>);

#[tauri::command]
pub async fn health_status(app: AppHandle, core: State<'_, MobileCore>) -> Reply<HealthStatus> {
    status(&core, read(app.android_platform().health_state().await)?).await
}

/// Asks only for what is missing. Without anything missing, Android would open an empty question.
#[tauri::command]
pub async fn health_request_permissions(
    app: AppHandle,
    core: State<'_, MobileCore>,
    request: HealthPermissionRequest,
) -> Reply<HealthStatus> {
    let account = core.signed_in().await.map_err(failed)?;
    let platform = app.android_platform();
    let mut state = read(platform.health_state().await)?;
    let missing: Vec<_> =
        request.types.into_iter().filter(|kind| !state.1.contains(kind)).map(name).collect();
    if !missing.is_empty() {
        state = read(platform.health_request_permissions(&missing).await)?;
    }
    health::connect(&account.storage, &state.1).await.map_err(failed)?;
    status(&core, state).await
}

#[tauri::command]
pub async fn health_sync(
    app: AppHandle,
    core: State<'_, MobileCore>,
    request: HealthSyncRequest,
) -> Reply<Option<SyncResult>> {
    let platform = app.android_platform();
    let source = HealthConnect::<Wry>(platform.inner());
    let account = core.signed_in().await.map_err(failed)?;
    let now = SystemClock.wall_ms();
    let result = health::sync(&account.storage, &source, now, request.automatic).await;
    // Also after a failure, because a part may have arrived.
    android::refresh_widget(&app, &account).await;
    result.map_err(failed)
}

#[tauri::command]
pub async fn health_disconnect(
    app: AppHandle,
    core: State<'_, MobileCore>,
    request: HealthDisconnectRequest,
) -> Reply<HealthStatus> {
    let account = core.signed_in().await.map_err(failed)?;
    health::disconnect(&account.storage, request.delete_imported).await.map_err(failed)?;
    android::refresh_widget(&app, &account).await;
    status(&core, read(app.android_platform().health_state().await)?).await
}

#[tauri::command]
pub async fn health_open(app: AppHandle, core: State<'_, MobileCore>) -> Reply<()> {
    core.signed_in().await.map_err(failed)?;
    let platform = app.android_platform();
    let (availability, _) = read(platform.health_state().await)?;
    platform.health_open().await.map_err(|error| match error {
        PlatformError::Unavailable if availability == HealthAvailability::UpdateRequired => {
            failed(HealthError::NoStore.into())
        }
        error => failed(health_error(error).into()),
    })
}

#[tauri::command]
pub async fn health_steps(
    core: State<'_, MobileCore>,
    request: HealthStepsRequest,
) -> Reply<Vec<DailySteps>> {
    let account = core.signed_in().await.map_err(failed)?;
    health::steps(&account.storage, request).await.map_err(failed)
}

#[tauri::command]
pub async fn activity_origin(
    core: State<'_, MobileCore>,
    request: ActivityOriginRequest,
) -> Reply<ActivityOrigin> {
    let account = core.signed_in().await.map_err(failed)?;
    overlap::origin(&account.storage, request.activity_id).await.map_err(failed)
}

#[tauri::command]
pub async fn overlap_resolve(
    app: AppHandle,
    core: State<'_, MobileCore>,
    request: OverlapRequest,
) -> Reply<ActivityOrigin> {
    let account = core.signed_in().await.map_err(failed)?;
    let origin = overlap::choose(&account.storage, request).await.map_err(failed)?;
    android::refresh_widget(&app, &account).await;
    Ok(origin)
}

fn read(state: Result<HealthState, PlatformError>) -> Reply<Read> {
    let state = state.map_err(|e| failed(health_error(e).into()))?;
    let granted = state.granted.into_iter().map(parse).collect::<Result<_, _>>()?;
    Ok((parse(state.availability)?, granted))
}

async fn status(core: &MobileCore, (availability, granted): Read) -> Reply<HealthStatus> {
    let account = core.signed_in().await.map_err(failed)?;
    health::status(&account.storage, availability, granted).await.map_err(failed)
}

fn parse<T: DeserializeOwned>(text: String) -> Reply<T> {
    serde_json::from_value(text.into()).map_err(|_| failed(CoreError::Corrupt("platform reply")))
}

fn name(kind: HealthDataType) -> &'static str {
    match kind {
        HealthDataType::Exercise => "EXERCISE",
        HealthDataType::Steps => "STEPS",
        HealthDataType::Distance => "DISTANCE",
        HealthDataType::HeartRate => "HEART_RATE",
    }
}

/// Keeps the error codes of the platform visible to the interface.
pub fn platform_failed(error: PlatformError) -> fitness_contracts::IpcError {
    match error {
        PlatformError::PermissionDenied => ErrorCode::PermissionDenied.into(),
        PlatformError::Unavailable => ErrorCode::CapabilityUnavailable.into(),
        PlatformError::Failed(name) => {
            eprintln!("Android call failed: {name}");
            ErrorCode::Internal.into()
        }
    }
}
