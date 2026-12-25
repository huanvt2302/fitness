//! Application services of the phone app. Runs with or without a Tauri window.

pub mod accounts;
mod api;
pub mod clock;
mod copies;
pub mod core;
mod deletion;
pub mod error;
mod files;
pub mod health;
mod jpeg;
mod pictures;
mod privacy;
pub mod redact;
pub mod reminders;
pub mod runs;
mod session;
mod settings;
mod social;
pub mod storage;
mod uploads;

pub use accounts::Account;
pub use clock::{Clock, SystemClock};
pub use core::{
    AccountObserver, BuildSettings, Changes, IdentityError, IdentitySource, MobileCore, Notice, Platform,
    SecretVault, VaultError,
};
pub use error::CoreError;
pub use storage::Storage;
