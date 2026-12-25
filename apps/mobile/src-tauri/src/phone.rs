//! An invented phone for tests.

use std::{path::Path, sync::Arc};

use async_trait::async_trait;
use fitness_mobile_core::{
    Account, AccountObserver, BuildSettings, IdentityError, IdentitySource, MobileCore, Platform,
    SecretVault, SystemClock, VaultError,
};
use uuid::Uuid;

const PERSON: Uuid = Uuid::from_u128(7);
/// 1 by 1 pixel, only the parts that the core checks.
pub const JPEG: [u8; 26] = [
    0xFF, 0xD8, 0xFF, 0xC0, 0, 11, 8, 0, 1, 0, 1, 1, 1, 0x11, 0, 0xFF, 0xDA, 0, 6, 1, 1, 0, 0, 1, 0xFF, 0xD9,
];

/// A phone on which `PERSON` signed in earlier, or nobody.
struct Phone {
    signed_in: bool,
}

#[async_trait]
impl SecretVault for Phone {
    async fn store(&self, _: &str, _: &str) -> Result<(), VaultError> {
        Ok(())
    }
    async fn load(&self, _: &str) -> Result<Option<String>, VaultError> {
        let session = format!(r#"{{"user":"{PERSON}","refresh_token":"invented"}}"#);
        Ok(self.signed_in.then_some(session))
    }
    async fn delete(&self, _: &str) -> Result<(), VaultError> {
        Ok(())
    }
}

#[async_trait]
impl IdentitySource for Phone {
    async fn google_token(&self, _: &str, _: &str) -> Result<Option<String>, IdentityError> {
        Ok(None)
    }
    async fn forget(&self) -> Result<(), IdentityError> {
        Ok(())
    }
}

#[async_trait]
impl AccountObserver for Phone {
    async fn account_opened(&self, _: &Arc<Account>) {}
    async fn account_closed(&self, _: Uuid) {}
}

pub async fn core(dir: &Path, signed_in: bool, settings: BuildSettings) -> MobileCore {
    std::fs::write(dir.join("active-account"), PERSON.to_string()).unwrap();
    let core = MobileCore::open(dir, Arc::new(SystemClock), settings).await.unwrap();
    let phone = Arc::new(Phone { signed_in });
    core.start(Platform { vault: phone.clone(), identity: phone.clone(), observer: phone }).await;
    core
}
