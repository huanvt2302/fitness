use std::path::Path;

use fitness_mobile_core::{CoreError, Storage};
use uuid::Uuid;

/// Used until sign-in exists (F01).
const LOCAL_ACCOUNT: Uuid = Uuid::nil();

pub struct AppState {
    pub storage: Storage,
}

impl AppState {
    pub async fn open(dir: &Path) -> Result<Self, CoreError> {
        Ok(Self { storage: Storage::open(dir, LOCAL_ACCOUNT).await? })
    }
}
