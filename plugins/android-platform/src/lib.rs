//! Android features that Rust cannot reach by itself. Contains no business rules.
//! The WebView has no access: only Rust code holds the [`AndroidPlatform`] handle.

use serde::{Deserialize, Serialize, de::DeserializeOwned};
use tauri::{
    Manager, Runtime,
    plugin::{Builder, TauriPlugin},
};
use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum PlatformError {
    #[error("permission denied")]
    PermissionDenied,
    #[error("not available on this device")]
    Unavailable,
    /// Carries Android's error name, never its message, which could hold personal data.
    #[error("Android call failed: {0}")]
    Failed(String),
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HealthState {
    /// `AVAILABLE`, `UPDATE_REQUIRED` or `UNAVAILABLE`.
    pub availability: String,
    pub granted: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AlarmEntry {
    pub alarm_id: i64,
    pub fire_at_ms: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PermissionResult {
    Granted,
    Denied,
    /// Android will not show the question again. Only system settings can change it.
    Blocked,
}

#[derive(Deserialize)]
struct Value<T> {
    value: T,
}

#[derive(Serialize)]
struct Nothing {}

pub struct AndroidPlatform<R: Runtime> {
    #[cfg(target_os = "android")]
    handle: tauri::plugin::PluginHandle<R>,
    #[cfg(not(target_os = "android"))]
    _runtime: std::marker::PhantomData<fn() -> R>,
}

impl<R: Runtime> AndroidPlatform<R> {
    #[cfg(target_os = "android")]
    async fn call<T: DeserializeOwned>(
        &self,
        command: &str,
        payload: impl Serialize,
    ) -> Result<T, PlatformError> {
        use tauri::plugin::mobile::PluginInvokeError;
        self.handle.run_mobile_plugin_async(command, payload).await.map_err(|error| match error {
            PluginInvokeError::InvokeRejected(response) => match response.code.as_deref() {
                Some("PERMISSION_DENIED") => PlatformError::PermissionDenied,
                Some("UNAVAILABLE") => PlatformError::Unavailable,
                code => PlatformError::Failed(code.unwrap_or("rejected").to_owned()),
            },
            _ => PlatformError::Failed("bridge".to_owned()),
        })
    }

    #[cfg(not(target_os = "android"))]
    async fn call<T: DeserializeOwned>(
        &self,
        _command: &str,
        _payload: impl Serialize,
    ) -> Result<T, PlatformError> {
        Err(PlatformError::Unavailable)
    }

    pub async fn health_state(&self) -> Result<HealthState, PlatformError> {
        self.call("healthState", Nothing {}).await
    }

    pub async fn health_request_permissions(&self, types: &[&str]) -> Result<HealthState, PlatformError> {
        self.call("healthRequestPermissions", serde_json::json!({ "types": types })).await
    }

    pub async fn health_new_token(&self) -> Result<String, PlatformError> {
        self.call("healthNewToken", Nothing {}).await.map(|v: Value<String>| v.value)
    }

    pub async fn health_range<T: DeserializeOwned>(
        &self,
        from_ms: i64,
        to_ms: i64,
        page: Option<String>,
    ) -> Result<T, PlatformError> {
        self.call("healthRange", serde_json::json!({ "fromMs": from_ms, "toMs": to_ms, "page": page })).await
    }

    pub async fn health_changes<T: DeserializeOwned>(&self, token: &str) -> Result<T, PlatformError> {
        self.call("healthChanges", serde_json::json!({ "token": token })).await
    }

    pub async fn location_permission(&self) -> Result<PermissionResult, PlatformError> {
        self.call("locationPermission", Nothing {}).await.map(|v: Value<_>| v.value)
    }

    pub async fn notification_permission(&self) -> Result<PermissionResult, PlatformError> {
        self.call("notificationPermission", Nothing {}).await.map(|v: Value<_>| v.value)
    }

    /// Call only after a tap, while the app is visible.
    pub async fn recording_start(&self, session_id: &str) -> Result<(), PlatformError> {
        self.call("recordingStart", serde_json::json!({ "sessionId": session_id })).await
    }

    /// Tells the service that the state changed in Rust, so it can follow.
    pub async fn recording_refresh(&self) -> Result<(), PlatformError> {
        self.call("recordingRefresh", Nothing {}).await
    }

    /// Cancels every earlier alarm and schedules these.
    pub async fn alarms_replace(&self, alarms: &[AlarmEntry]) -> Result<(), PlatformError> {
        self.call("alarmsReplace", serde_json::json!({ "alarms": alarms })).await
    }

    pub async fn secret_store(&self, name: &str, value: &str) -> Result<(), PlatformError> {
        self.call("secretStore", serde_json::json!({ "name": name, "value": value })).await
    }

    pub async fn secret_load(&self, name: &str) -> Result<Option<String>, PlatformError> {
        self.call("secretLoad", serde_json::json!({ "name": name })).await.map(|v: Value<_>| v.value)
    }

    pub async fn secret_delete(&self, name: &str) -> Result<(), PlatformError> {
        self.call("secretDelete", serde_json::json!({ "name": name })).await
    }
}

pub trait AndroidPlatformExt<R: Runtime> {
    fn android_platform(&self) -> tauri::State<'_, AndroidPlatform<R>>;
}

impl<R: Runtime, T: Manager<R>> AndroidPlatformExt<R> for T {
    fn android_platform(&self) -> tauri::State<'_, AndroidPlatform<R>> {
        self.state::<AndroidPlatform<R>>()
    }
}

#[must_use]
pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("android-platform")
        .setup(|app, _api| {
            app.manage(AndroidPlatform::<R> {
                #[cfg(target_os = "android")]
                handle: _api
                    .register_android_plugin("vn.fluxion.fitnesscircle.platform", "PlatformPlugin")?,
                #[cfg(not(target_os = "android"))]
                _runtime: std::marker::PhantomData,
            });
            Ok(())
        })
        .build()
}
