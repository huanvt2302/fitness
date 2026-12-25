//! One core per process, shared by the interface and Android services.

use std::{path::Path, sync::Arc};

use fitness_mobile_core::{CoreError, MobileCore, SystemClock};
use tokio::sync::OnceCell;
use tracing_subscriber::{filter::Targets, fmt, layer::SubscriberExt, util::SubscriberInitExt};

use crate::build_settings::build_settings;

static CORE: OnceCell<MobileCore> = OnceCell::const_new();

/// Opens the core, or returns the one already open. Does not need a window.
pub async fn get(dir: &Path) -> Result<&'static MobileCore, CoreError> {
    CORE.get_or_try_init(|| async {
        write_log();
        MobileCore::open(dir, Arc::new(SystemClock), build_settings()).await
    })
    .await
}

/// Only messages of the core reach Android's log. Libraries could write addresses.
fn write_log() {
    let layer = fmt::layer().with_ansi(false).without_time().with_writer(std::io::stderr);
    let core = Targets::new().with_target("fitness_mobile_core", tracing::Level::WARN);
    // Fails only when there is a log already.
    let _ = tracing_subscriber::registry().with(layer).with(core).try_init();
}
