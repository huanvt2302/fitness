//! Application services of the phone app. Runs with or without a Tauri window.

pub mod clock;
pub mod error;
pub mod health;
pub mod redact;
pub mod reminders;
pub mod runs;
pub mod storage;

pub use clock::{Clock, SystemClock};
pub use error::CoreError;
pub use storage::Storage;
