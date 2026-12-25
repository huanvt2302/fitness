//! One core per process, shared by the interface and Android services.

use std::{path::Path, sync::Arc};

use fitness_mobile_core::{CoreError, MobileCore, SystemClock};
use tokio::sync::OnceCell;
use tracing_subscriber::{filter::Targets, fmt, layer::SubscriberExt, util::SubscriberInitExt};

use crate::{build_settings::build_settings, data_commands::watch_panics};

static CORE: OnceCell<MobileCore> = OnceCell::const_new();

/// Opens the core, or returns the one already open. Does not need a window.
pub async fn get(dir: &Path) -> Result<&'static MobileCore, CoreError> {
    CORE.get_or_try_init(|| open(dir)).await
}

/// Like [`get`], for Android services. "Nobody is signed in" makes them cancel reminders, so records that
/// cannot be opened are an error here. A core without them is not kept, so the next call tries again.
#[cfg(any(target_os = "android", test))]
pub async fn for_service(dir: &Path) -> Result<&'static MobileCore, CoreError> {
    let core = CORE
        .get_or_try_init(|| async {
            let core = open(dir).await?;
            check_opened(&core, dir)?;
            Ok::<_, CoreError>(core)
        })
        .await?;
    // The interface may have opened it.
    check_opened(core, dir)?;
    Ok(core)
}

/// The core keeps the file `active-account` while somebody is signed in.
#[cfg(any(target_os = "android", test))]
fn check_opened(core: &MobileCore, dir: &Path) -> Result<(), CoreError> {
    if core.account().is_none() && dir.join("active-account").exists() {
        return Err(std::io::Error::other("the records are not open").into());
    }
    Ok(())
}

async fn open(dir: &Path) -> Result<MobileCore, CoreError> {
    write_log();
    watch_panics(dir);
    MobileCore::open(dir, Arc::new(SystemClock), build_settings()).await
}

/// Only messages of the core reach Android's log. Libraries could write addresses.
fn write_log() {
    let layer = fmt::layer().with_ansi(false).without_time().with_writer(std::io::stderr);
    let core = Targets::new().with_target("fitness_mobile_core", tracing::Level::WARN);
    // Fails only when there is a log already.
    let _ = tracing_subscriber::registry().with(layer).with(core).try_init();
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::*;

    /// The only test that may fill `CORE`.
    #[tokio::test]
    async fn records_that_cannot_be_opened_are_an_error_and_tried_again() {
        let dir = tempfile::TempDir::new().unwrap();
        std::fs::write(dir.path().join("active-account"), Uuid::from_u128(7).to_string()).unwrap();
        // The folder of drafts cannot be created.
        std::fs::write(dir.path().join("social"), "").unwrap();
        assert!(matches!(for_service(dir.path()).await, Err(CoreError::File(_))));

        std::fs::remove_file(dir.path().join("social")).unwrap();
        assert!(for_service(dir.path()).await.unwrap().account().is_some());
    }
}
