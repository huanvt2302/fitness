//! Gives the core what only Android has: the Keystore, Google's sign-in sheet and alarms.

use std::{sync::Arc, time::Duration};

use async_trait::async_trait;
use fitness_contracts::Theme;
use fitness_mobile_core::{
    Account, AccountObserver, IdentityError, IdentitySource, MobileCore, Now, Platform, SecretVault,
    SystemClock, VaultError,
    reminders::{self, Alarms},
};
use jiff::tz::TimeZone;
use tauri::AppHandle;
use tauri_plugin_android_platform::{AlarmEntry, AndroidPlatformExt, PlatformError};
use tokio::sync::{Mutex, OnceCell};
use uuid::Uuid;

use crate::data_commands::collect_problems;

struct Android(AppHandle);

/// Connects the core to Android. Commands wait until this has finished, and waiting posts are sent after it.
pub fn start(app: &AppHandle, core: MobileCore) {
    let android = Arc::new(Android(app.clone()));
    tauri::async_runtime::spawn(async move {
        show_theme(&android.0, core.settings().theme).await;
        collect_problems(&android.0, &core).await;
        // Android ended the app before the core could take these over. No picker can be open yet.
        if let Err(error) = android.0.android_platform().photos_clear().await {
            eprintln!("old pictures could not be deleted: {error}");
        }
        core.start(Platform { vault: android.clone(), identity: android.clone(), observer: android }).await;
    });
}

/// The interface colors itself. Only Rust can reach the clock and signal signs above it.
pub async fn show_theme(app: &AppHandle, theme: Theme) {
    if let Err(error) = app.android_platform().theme_show(is_dark(theme)).await {
        eprintln!("the status bar could not follow the theme: {error}");
    }
}

/// Changes only while the app is not running.
static BOOT_COUNT: OnceCell<i64> = OnceCell::const_new();
/// A list that was calculated earlier must not replace a newer one.
static ALARMS: Mutex<()> = Mutex::const_new(());

pub async fn now(app: &AppHandle) -> Now {
    let count = BOOT_COUNT.get_or_init(|| async { app.android_platform().boot_count().await.unwrap_or(-1) });
    Now::read(&SystemClock, *count.await, TimeZone::system())
}

/// Gives Android the alarms of the plan, and the widget its new text. A failure does not undo what the person did.
pub async fn set_reminders(app: &AppHandle, account: &Account) {
    {
        let _order = ALARMS.lock().await;
        match reminders::rebuild(&account.storage, &now(app).await).await {
            Ok(alarms) => replace_alarms(app, alarms).await,
            Err(error) => eprintln!("reminders could not be calculated: {error}"),
        }
    }
    refresh_widget(app, account).await;
}

/// The widget reads its text itself, later and without this lock.
pub async fn refresh_widget(app: &AppHandle, _account: &Account) {
    show_widget(app).await;
}

async fn show_widget(app: &AppHandle) {
    if let Err(error) = app.android_platform().widget_refresh().await {
        eprintln!("the widget could not be refreshed: {error}");
    }
}

async fn replace_alarms(app: &AppHandle, Alarms { alarms, refresh_daily }: Alarms) {
    let alarms: Vec<_> =
        alarms.into_iter().map(|a| AlarmEntry { alarm_id: a.alarm_id, fire_at_ms: a.fire_at_ms }).collect();
    if let Err(error) = app.android_platform().alarms_replace(&alarms, refresh_daily).await {
        eprintln!("reminders could not be set: {error}");
    }
}

/// Counts down to the end of a rest, or removes the countdown when no rest is left.
pub async fn show_rest(app: &AppHandle, now_ms: i64, ends_at_ms: Option<i64>) {
    let left = ends_at_ms.and_then(|end| u64::try_from(end - now_ms).ok()).map(Duration::from_millis);
    let seconds = left.and_then(|left| u32::try_from(left.as_secs()).ok()).filter(|seconds| *seconds > 0);
    let platform = app.android_platform();
    let shown = match seconds {
        Some(seconds) => platform.rest_show(seconds).await,
        None => platform.rest_hide().await,
    };
    if let Err(error) = shown {
        eprintln!("the rest could not be shown: {error}");
    }
}

pub async fn hide_rest(app: &AppHandle, _account: &Account) {
    show_rest(app, 0, None).await;
}

/// `None` follows the phone.
fn is_dark(theme: Theme) -> Option<bool> {
    match theme {
        Theme::System => None,
        Theme::Light => Some(false),
        Theme::Dark => Some(true),
    }
}

fn vault_failed(error: PlatformError) -> VaultError {
    eprintln!("secret storage failed: {error}");
    VaultError
}

fn identity_failed(error: PlatformError) -> IdentityError {
    eprintln!("Google sign-in failed: {error}");
    match error {
        PlatformError::Unavailable => IdentityError::Unavailable,
        PlatformError::PermissionDenied | PlatformError::Failed(_) => IdentityError::Failed,
    }
}

#[async_trait]
impl SecretVault for Android {
    async fn store(&self, name: &str, text: &str) -> Result<(), VaultError> {
        self.0.android_platform().secret_store(name, text).await.map_err(vault_failed)
    }

    async fn load(&self, name: &str) -> Result<Option<String>, VaultError> {
        self.0.android_platform().secret_load(name).await.map_err(vault_failed)
    }

    async fn delete(&self, name: &str) -> Result<(), VaultError> {
        self.0.android_platform().secret_delete(name).await.map_err(vault_failed)
    }
}

#[async_trait]
impl IdentitySource for Android {
    async fn google_token(
        &self,
        client_id: &str,
        hashed_nonce: &str,
    ) -> Result<Option<String>, IdentityError> {
        self.0.android_platform().google_id_token(client_id, hashed_nonce).await.map_err(identity_failed)
    }

    async fn forget(&self) -> Result<(), IdentityError> {
        self.0.android_platform().google_clear_state().await.map_err(identity_failed)
    }
}

/// Alarms belong to the open account. Android keeps them while the app is closed.
#[async_trait]
impl AccountObserver for Android {
    async fn account_opened(&self, account: &Arc<Account>) {
        set_reminders(&self.0, account).await;
    }

    async fn account_closed(&self, _account: Uuid) {
        let _order = ALARMS.lock().await;
        replace_alarms(&self.0, Alarms::default()).await;
        show_rest(&self.0, 0, None).await;
        show_widget(&self.0).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_missing_google_is_unavailable() {
        assert_eq!(identity_failed(PlatformError::Unavailable), IdentityError::Unavailable);
        for error in [PlatformError::PermissionDenied, PlatformError::Failed("INTERRUPTED".into())] {
            assert_eq!(identity_failed(error), IdentityError::Failed);
        }
    }
}
