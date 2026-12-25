//! Commands for the widget on the home screen.

use fitness_contracts::{WidgetSettings, WidgetStatus};
use fitness_mobile_core::{CoreError, MobileCore, widget};
use tauri::{AppHandle, State};
use tauri_plugin_android_platform::{AndroidPlatformExt, PlatformError};

use crate::{
    android,
    commands::{Reply, failed},
    health_commands::platform_failed,
};

#[tauri::command]
pub async fn widget_status(app: AppHandle, core: State<'_, MobileCore>) -> Reply<WidgetStatus> {
    let account = core.signed_in().await.map_err(failed)?;
    let settings = widget::settings(&account.storage).await.map_err(failed)?;
    let state = app.android_platform().widget_state().await.map_err(platform_failed)?;
    Ok(WidgetStatus { settings, can_add: state.can_add, placed: state.placed })
}

#[tauri::command]
pub async fn widget_update(
    app: AppHandle,
    core: State<'_, MobileCore>,
    request: WidgetSettings,
) -> Reply<WidgetStatus> {
    let account = core.signed_in().await.map_err(failed)?;
    widget::update(&account.storage, &request).await.map_err(failed)?;
    android::refresh_widget(&app, &account).await;
    widget_status(app, core).await
}

#[tauri::command]
pub async fn widget_add(app: AppHandle, core: State<'_, MobileCore>) -> Reply<()> {
    core.signed_in().await.map_err(failed)?;
    app.android_platform().widget_add().await.map_err(|error| match error {
        PlatformError::Unavailable => failed(CoreError::Unavailable("widget", "unavailable")),
        error => platform_failed(error),
    })
}
