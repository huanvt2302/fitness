//! Gives the core what only Android has: the Keystore, Google's sign-in sheet and alarms.

use std::sync::Arc;

use async_trait::async_trait;
use fitness_contracts::Theme;
use fitness_mobile_core::{
    Account, AccountObserver, Clock, IdentityError, IdentitySource, MobileCore, Platform, SecretVault,
    SystemClock, VaultError, reminders,
};
use jiff::tz::TimeZone;
use tauri::AppHandle;
use tauri_plugin_android_platform::{AlarmEntry, AndroidPlatformExt, PlatformError};
use uuid::Uuid;

struct Android(AppHandle);

/// Connects the core to Android. Commands wait until this has finished, and waiting posts are sent after it.
pub fn start(app: &AppHandle, core: MobileCore) {
    let android = Arc::new(Android(app.clone()));
    tauri::async_runtime::spawn(async move {
        show_theme(&android.0, core.settings().theme).await;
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
        match reminders::rebuild(&account.storage, &TimeZone::system(), SystemClock.wall_ms(), None).await {
            Ok(alarms) => {
                let alarms: Vec<_> = alarms
                    .into_iter()
                    .map(|a| AlarmEntry { alarm_id: a.alarm_id, fire_at_ms: a.fire_at_ms })
                    .collect();
                self.replace_alarms(&alarms).await;
            }
            Err(error) => eprintln!("reminders could not be calculated: {error}"),
        }
    }

    async fn account_closed(&self, _account: Uuid) {
        self.replace_alarms(&[]).await;
    }
}

impl Android {
    async fn replace_alarms(&self, alarms: &[AlarmEntry]) {
        if let Err(error) = self.0.android_platform().alarms_replace(alarms).await {
            eprintln!("reminders could not be set: {error}");
        }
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
