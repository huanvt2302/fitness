//! One core per process, shared by the interface and Android services.

use std::{path::Path, sync::Arc};

use fitness_mobile_core::{CoreError, Storage, SystemClock, runs::RunService};
use tokio::sync::OnceCell;
use uuid::Uuid;

/// Used until sign-in exists (F01).
const LOCAL_ACCOUNT: Uuid = Uuid::nil();

static CORE: OnceCell<Core> = OnceCell::const_new();

pub struct Core {
    pub storage: Storage,
    pub runs: RunService,
}

impl Core {
    /// Opens the core, or returns the one already open. Does not need a window.
    pub async fn get(dir: &Path) -> Result<&'static Self, CoreError> {
        CORE.get_or_try_init(|| Self::open(dir)).await
    }

    async fn open(dir: &Path) -> Result<Self, CoreError> {
        let storage = Storage::open(dir, LOCAL_ACCOUNT).await?;
        let runs = RunService::new(storage.clone(), Arc::new(SystemClock)).await?;
        Ok(Self { storage, runs })
    }
}
