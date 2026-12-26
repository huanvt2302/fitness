//! Android features that Rust cannot reach by itself. Contains no business rules.
//! The WebView has no access: only Rust code holds the [`AndroidPlatform`] handle.

use std::path::{Path, PathBuf};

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

impl PlatformError {
    #[cfg(any(target_os = "android", test))]
    fn from_code(code: Option<&str>) -> Self {
        match code {
            Some("PERMISSION_DENIED") => Self::PermissionDenied,
            Some("UNAVAILABLE") => Self::Unavailable,
            code => Self::Failed(code.unwrap_or("rejected").to_owned()),
        }
    }
}

/// Why no picture could be prepared. Closing the picker or camera is not an error.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum PhotoError {
    /// Another picker or camera is already open, usually after two fast taps.
    #[error("another picture is being chosen")]
    Busy,
    /// Damaged, not a picture, or in a cloud album that cannot be read.
    #[error("the file cannot be read as a picture")]
    Unreadable,
    #[error("the phone has no free storage")]
    StorageFull,
    /// `Unavailable` means that the phone has no camera app.
    #[error(transparent)]
    Platform(PlatformError),
}

impl From<PlatformError> for PhotoError {
    fn from(error: PlatformError) -> Self {
        match error {
            PlatformError::Failed(code) if code == "BUSY" => Self::Busy,
            PlatformError::Failed(code) if code == "UNREADABLE_PICTURE" => Self::Unreadable,
            PlatformError::Failed(code) if code == "STORAGE_FULL" => Self::StorageFull,
            other => Self::Platform(other),
        }
    }
}

/// An upright JPEG without metadata in the app's private folder. The caller moves or deletes it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Photo {
    pub path: PathBuf,
    pub width: u32,
    pub height: u32,
}

/// Why a file was not saved or opened. Closing the dialog is not an error.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum TransferError {
    #[error("another dialog is open")]
    Busy,
    #[error("the file cannot be read")]
    Unreadable,
    #[error("the file is too large")]
    TooLarge,
    /// On the phone or at the chosen place.
    #[error("no free storage")]
    StorageFull,
    #[error("the file was not saved")]
    NotSaved,
    /// `Unavailable` means that the phone has no app for files.
    #[error(transparent)]
    Platform(PlatformError),
}

impl From<PlatformError> for TransferError {
    fn from(error: PlatformError) -> Self {
        let PlatformError::Failed(code) = error else { return Self::Platform(error) };
        match &*code {
            "BUSY" => Self::Busy,
            "UNREADABLE_FILE" => Self::Unreadable,
            "TOO_LARGE" => Self::TooLarge,
            "STORAGE_FULL" => Self::StorageFull,
            "NOT_SAVED" => Self::NotSaved,
            _ => Self::Platform(PlatformError::Failed(code)),
        }
    }
}

/// What is unpacked at most. Entries whose name begins with one of `skip` are passed over.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferLimits {
    pub skip: Vec<&'static str>,
    pub max_entries: usize,
    pub max_entry_bytes: u64,
    pub max_total_bytes: u64,
}

/// `name` as it is in the ZIP, `path` where the entry is now.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct UnpackedEntry {
    pub name: String,
    pub path: PathBuf,
    pub bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LastExit {
    pub at_ms: i64,
    /// `CRASH`, `CRASH_NATIVE` or `ANR`.
    pub reason: String,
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
#[serde(rename_all = "camelCase")]
pub struct ReminderState {
    /// Notifications of the app and of the channel for reminders are on.
    pub allowed: bool,
    /// The person or the phone limits work in the background, so reminders can fail.
    pub background_restricted: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WidgetState {
    /// The home screen lets an app ask for a place.
    pub can_add: bool,
    /// Widgets on the home screen now.
    pub placed: u32,
}

#[derive(Deserialize)]
struct BootCount {
    count: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PermissionResult {
    Granted,
    Denied,
    /// Android will not show the question again. Only system settings can change it.
    Blocked,
    /// Only for the location: a position that can be wrong by kilometres.
    Approximate,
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
            PluginInvokeError::InvokeRejected(response) => PlatformError::from_code(response.code.as_deref()),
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

    /// Fits the signs of the status bar to the theme of the app, now and for every later screen of this process.
    /// `None` follows the phone.
    pub async fn theme_show(&self, dark: Option<bool>) -> Result<(), PlatformError> {
        self.call("themeShow", serde_json::json!({ "dark": dark })).await
    }

    /// While the app is in front, the screen does not turn off by itself.
    pub async fn screen_keep_on(&self, on: bool) -> Result<(), PlatformError> {
        self.call("screenKeepOn", serde_json::json!({ "on": on })).await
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

    pub async fn health_steps<T: DeserializeOwned>(&self, days: u32) -> Result<T, PlatformError> {
        self.call("healthSteps", serde_json::json!({ "days": days })).await
    }

    /// Opens the permissions of this app in Health Connect, or its page in the store when it must be updated.
    pub async fn health_open(&self) -> Result<(), PlatformError> {
        self.call("healthOpen", Nothing {}).await
    }

    pub async fn location_permission(&self) -> Result<PermissionResult, PlatformError> {
        self.call("locationPermission", Nothing {}).await.map(|v: Value<_>| v.value)
    }

    pub async fn notification_permission(&self) -> Result<PermissionResult, PlatformError> {
        self.call("notificationPermission", Nothing {}).await.map(|v: Value<_>| v.value)
    }

    /// What this phone allows now. Asks the person nothing.
    pub async fn recording_check<T: DeserializeOwned>(&self) -> Result<T, PlatformError> {
        self.call("recordingCheck", Nothing {}).await
    }

    /// Call only after a tap, while the app is visible.
    pub async fn recording_start(&self, session_id: &str) -> Result<(), PlatformError> {
        self.call("recordingStart", serde_json::json!({ "sessionId": session_id })).await
    }

    /// Tells the service that the state changed in Rust, so it can follow.
    pub async fn recording_refresh(&self) -> Result<(), PlatformError> {
        self.call("recordingRefresh", Nothing {}).await
    }

    /// Cancels every earlier alarm and schedules these. `refresh_daily` asks Rust for a new list every day.
    pub async fn alarms_replace(
        &self,
        alarms: &[AlarmEntry],
        refresh_daily: bool,
    ) -> Result<(), PlatformError> {
        self.call("alarmsReplace", serde_json::json!({ "alarms": alarms, "refreshDaily": refresh_daily }))
            .await
    }

    pub async fn reminder_state(&self) -> Result<ReminderState, PlatformError> {
        self.call("reminderState", Nothing {}).await
    }

    /// Opens a page of the phone's settings about this app: `NOTIFICATIONS`, `APP`, or `LOCATION` for the whole phone.
    pub async fn phone_page_open(&self, page: &str) -> Result<(), PlatformError> {
        self.call("phonePageOpen", serde_json::json!({ "page": page })).await
    }

    /// `Unavailable` when the phone has no browser.
    pub async fn policy_open(&self, url: &str) -> Result<(), PlatformError> {
        self.call("phonePageOpen", serde_json::json!({ "page": "POLICY", "url": url })).await
    }

    /// Asks for a place and packs the folder there. `false` when the person closes the dialog.
    pub async fn transfer_save(&self, folder: &Path, name: &str) -> Result<bool, TransferError> {
        let payload = serde_json::json!({ "folder": folder, "name": name });
        Ok(self.call("transferSave", payload).await.map(|v: Value<_>| v.value)?)
    }

    /// Asks for a file and unpacks it into the folder. `None` when the person closes the dialog.
    pub async fn transfer_open(
        &self,
        folder: &Path,
        limits: &TransferLimits,
    ) -> Result<Option<Vec<UnpackedEntry>>, TransferError> {
        let mut payload = serde_json::json!(limits);
        payload["folder"] = serde_json::json!(folder);
        Ok(self.call("transferOpen", payload).await.map(|v: Value<_>| v.value)?)
    }

    /// The last unexpected end of the app. Always `None` below Android 11.
    pub async fn last_exit(&self) -> Result<Option<LastExit>, PlatformError> {
        self.call("lastExit", Nothing {}).await.map(|v: Value<_>| v.value)
    }

    /// How often the phone was started, or -1 when Android does not tell.
    pub async fn boot_count(&self) -> Result<i64, PlatformError> {
        self.call("bootCount", Nothing {}).await.map(|c: BootCount| c.count)
    }

    /// Counts down in a notification and tells when the rest is over. Replaces an earlier rest.
    pub async fn rest_show(&self, seconds: u32) -> Result<(), PlatformError> {
        self.call("restShow", serde_json::json!({ "seconds": seconds })).await
    }

    pub async fn rest_hide(&self) -> Result<(), PlatformError> {
        self.call("restHide", Nothing {}).await
    }

    pub async fn widget_state(&self) -> Result<WidgetState, PlatformError> {
        self.call("widgetState", Nothing {}).await
    }

    /// Android asks the person where the widget goes. `Unavailable` when the home screen cannot do that.
    pub async fn widget_add(&self) -> Result<(), PlatformError> {
        self.call("widgetAdd", Nothing {}).await
    }

    /// The widget reads its text from the core again, soon after this has returned.
    pub async fn widget_refresh(&self) -> Result<(), PlatformError> {
        self.call("widgetRefresh", Nothing {}).await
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

    /// Opens Android's picture picker. `None` when the person closes it.
    pub async fn photo_pick(&self) -> Result<Option<Photo>, PhotoError> {
        Ok(self.call("photoPick", Nothing {}).await.map(|v: Value<_>| v.value)?)
    }

    /// Opens the phone's camera app. `None` when the person takes no picture.
    pub async fn photo_capture(&self) -> Result<Option<Photo>, PhotoError> {
        Ok(self.call("photoCapture", Nothing {}).await.map(|v: Value<_>| v.value)?)
    }

    /// Deletes every prepared picture that the caller has not moved away.
    pub async fn photos_clear(&self) -> Result<(), PlatformError> {
        self.call("photosClear", Nothing {}).await
    }

    /// Asks Google for an identity token. `hashed_nonce` is the SHA-256 of the nonce, in hex.
    /// `None` when the person closes Google's sheet, or when a newer request replaced this one.
    /// `Unavailable` when the phone has no Google account or no Google Play services.
    pub async fn google_id_token(
        &self,
        server_client_id: &str,
        hashed_nonce: &str,
    ) -> Result<Option<String>, PlatformError> {
        let payload = serde_json::json!({ "serverClientId": server_client_id, "hashedNonce": hashed_nonce });
        self.call("googleIdToken", payload).await.map(|v: Value<_>| v.value)
    }

    /// Makes the next sign-in show Google's account chooser again.
    pub async fn google_clear_state(&self) -> Result<(), PlatformError> {
        self.call("googleClearState", Nothing {}).await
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

#[cfg(test)]
mod tests {
    use super::*;

    fn photo_error(code: &str) -> PhotoError {
        PlatformError::from_code(Some(code)).into()
    }

    #[test]
    fn android_codes_become_typed_errors() {
        assert_eq!(photo_error("BUSY"), PhotoError::Busy);
        assert_eq!(photo_error("UNREADABLE_PICTURE"), PhotoError::Unreadable);
        assert_eq!(photo_error("STORAGE_FULL"), PhotoError::StorageFull);
        assert_eq!(photo_error("UNAVAILABLE"), PhotoError::Platform(PlatformError::Unavailable));
        assert_eq!(photo_error("IO"), PhotoError::Platform(PlatformError::Failed("IO".into())));
        assert_eq!(PlatformError::from_code(Some("PERMISSION_DENIED")), PlatformError::PermissionDenied);
        assert_eq!(PlatformError::from_code(None), PlatformError::Failed("rejected".into()));
    }

    #[test]
    fn a_file_that_was_not_saved_has_its_own_errors() {
        let error = |code: &str| TransferError::from(PlatformError::from_code(Some(code)));
        assert_eq!(error("BUSY"), TransferError::Busy);
        assert_eq!(error("UNREADABLE_FILE"), TransferError::Unreadable);
        assert_eq!(error("TOO_LARGE"), TransferError::TooLarge);
        assert_eq!(error("STORAGE_FULL"), TransferError::StorageFull);
        assert_eq!(error("NOT_SAVED"), TransferError::NotSaved);
        assert_eq!(error("UNAVAILABLE"), TransferError::Platform(PlatformError::Unavailable));
        assert_eq!(error("IO"), TransferError::Platform(PlatformError::Failed("IO".into())));
    }

    #[test]
    fn a_closed_picker_is_none_and_a_picture_is_read() {
        let closed: Value<Option<Photo>> = serde_json::from_str(r#"{"value":null}"#).unwrap();
        assert_eq!(closed.value, None);
        let json = r#"{"value":{"path":"/data/a.jpg","width":2048,"height":1536}}"#;
        let picture: Value<Option<Photo>> = serde_json::from_str(json).unwrap();
        let expected = Photo { path: "/data/a.jpg".into(), width: 2048, height: 1536 };
        assert_eq!(picture.value, Some(expected));
    }
}
