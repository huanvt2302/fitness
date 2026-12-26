//! Application services of the phone app. Runs with or without a Tauri window.

pub mod accounts;
pub mod activities;
mod api;
mod archive;
pub mod clock;
pub mod coach;
pub mod companion;
mod copies;
pub mod core;
mod data;
mod deletion;
pub mod error;
mod files;
pub mod goals;
mod groups;
pub mod gym;
pub mod health;
pub mod journey;
mod jpeg;
mod notifications;
pub mod overlap;
pub mod personal;
mod pictures;
pub mod plans;
mod privacy;
pub mod problems;
pub mod progress;
mod quick_log;
pub mod ready;
pub mod redact;
pub mod reminders;
pub mod running;
pub mod runs;
mod session;
mod settings;
mod social;
pub mod storage;
mod text;
pub mod training;
mod uploads;
pub mod widget;
pub mod workouts;

pub use accounts::Account;
pub use archive::{MAX_ENTRIES, MAX_ENTRY_BYTES, MAX_TOTAL_BYTES, Transfer, Unpacked};
pub use clock::{Clock, Now, SystemClock};
pub use core::{
    AccountObserver, BuildSettings, Changes, IdentityError, IdentitySource, MobileCore, Notice, Platform,
    SecretVault, VaultError,
};
pub use error::CoreError;
pub use storage::Storage;
