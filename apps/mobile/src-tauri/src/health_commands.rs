use fitness_contracts::{ErrorCode, HealthDataType, HealthPermissionRequest, HealthStatus, SyncResult};
use fitness_mobile_core::{Clock, CoreError, MobileCore, SystemClock, health};
use serde::de::DeserializeOwned;
use tauri::{AppHandle, State, Wry};
use tauri_plugin_android_platform::{AndroidPlatformExt, HealthState, PlatformError};

use crate::{
    commands::{Reply, failed},
    health_source::{HealthConnect, health_error},
};

#[tauri::command]
pub async fn health_status(app: AppHandle, core: State<'_, MobileCore>) -> Reply<HealthStatus> {
    status(&core, app.android_platform().health_state().await).await
}

#[tauri::command]
pub async fn health_request_permissions(
    app: AppHandle,
    core: State<'_, MobileCore>,
    request: HealthPermissionRequest,
) -> Reply<HealthStatus> {
    let types: Vec<_> = request.types.into_iter().map(name).collect();
    status(&core, app.android_platform().health_request_permissions(&types).await).await
}

#[tauri::command]
pub async fn health_sync(app: AppHandle, core: State<'_, MobileCore>) -> Reply<SyncResult> {
    let platform = app.android_platform();
    let source = HealthConnect::<Wry>(platform.inner());
    let account = core.signed_in().await.map_err(failed)?;
    health::sync(&account.storage, &source, SystemClock.wall_ms()).await.map_err(failed)
}

async fn status(core: &MobileCore, state: Result<HealthState, PlatformError>) -> Reply<HealthStatus> {
    let account = core.signed_in().await.map_err(failed)?;
    let state = state.map_err(|e| failed(health_error(e).into()))?;
    Ok(HealthStatus {
        availability: parse(state.availability)?,
        granted: state.granted.into_iter().map(parse).collect::<Result<_, _>>()?,
        last_sync_ms: health::last_sync_ms(&account.storage).await.map_err(failed)?,
    })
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
