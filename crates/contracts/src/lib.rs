//! Types shared by the interface, the mobile core and the API.
//! `cargo run -p fitness-contracts --bin export-types` generates the TypeScript version.

#[macro_use]
mod macros;

macro_rules! names {
    ($($name:ident { $($variant:ident),+ $(,)? })+) => { $(
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
        #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
        pub enum $name { $($variant),+ }
    )+ };
}

macro_rules! answers {
    ($($(#[$meta:meta])* $name:ident { $($field:ident: $ty:ty),+ $(,)? })+) => { $(
        #[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
        #[serde(rename_all = "camelCase")]
        $(#[$meta])*
        pub struct $name { $(pub $field: $ty),+ }
    )+ };
}

/// Also used inside answers. Unknown fields are refused.
macro_rules! requests {
    ($($name:ident { $($field:ident: $ty:ty),+ $(,)? })+) => { $(
        #[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
        #[serde(rename_all = "camelCase", deny_unknown_fields)]
        pub struct $name { $(pub $field: $ty),+ }
    )+ };
}

pub mod coach;
pub mod companion;
pub mod data;
pub mod errors;
pub mod fitness;
pub mod groups;
pub mod personal;
pub mod rest;
pub mod running;
pub mod social;
pub mod training;
pub mod typescript;

pub use coach::*;
pub use companion::*;
pub use data::*;
pub use fitness::*;
pub use groups::*;
pub use personal::*;
pub use running::*;
pub use social::*;
pub use training::*;

use fitness_domain::{ActivityType, DataSource, ValidationError};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ErrorCode {
    Validation,
    Unauthenticated,
    NotFound,
    Conflict,
    Offline,
    RateLimited,
    PermissionDenied,
    CapabilityUnavailable,
    Storage,
    Internal,
}

impl ErrorCode {
    #[must_use]
    pub fn is_retryable(self) -> bool {
        matches!(self, Self::Offline | Self::RateLimited | Self::Storage | Self::Internal)
    }

    fn message_key(self) -> &'static str {
        match self {
            Self::Validation => "error.validation",
            Self::Unauthenticated => "error.unauthenticated",
            Self::NotFound => "error.notFound",
            Self::Conflict => "error.conflict",
            Self::Offline => "error.offline",
            Self::RateLimited => "error.rateLimited",
            Self::PermissionDenied => "error.permissionDenied",
            Self::CapabilityUnavailable => "error.capabilityUnavailable",
            Self::Storage => "error.storage",
            Self::Internal => "error.internal",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct FieldError {
    pub field: String,
    pub reason: String,
}

/// The only error shape the interface receives. It never contains internal details.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct IpcError {
    pub code: ErrorCode,
    /// A translation key, not text to display.
    pub message_key: String,
    pub retryable: bool,
    pub fields: Vec<FieldError>,
}

impl From<ErrorCode> for IpcError {
    fn from(code: ErrorCode) -> Self {
        Self {
            code,
            message_key: code.message_key().to_owned(),
            retryable: code.is_retryable(),
            fields: Vec::new(),
        }
    }
}

impl From<ValidationError> for IpcError {
    fn from(error: ValidationError) -> Self {
        Self {
            fields: vec![FieldError { field: error.field.to_owned(), reason: error.reason.to_owned() }],
            ..ErrorCode::Validation.into()
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Page<T> {
    pub items: Vec<T>,
    pub next_cursor: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SessionState {
    SignedOut,
    /// Signed in, but the profile is not created yet.
    NeedsProfile,
    SignedIn,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AppStatus {
    pub app_version: String,
    /// `null` while signed out, because no account's database is open.
    pub schema_version: Option<i64>,
    pub session: SessionState,
    /// The build knows the address of the privacy policy.
    pub has_policy: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
#[ts(rename = "ActivityType")]
pub enum ActivityKind {
    Gym,
    Running,
    Walking,
    Cycling,
    Swimming,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
#[ts(rename = "DataSource")]
pub enum SourceKind {
    Manual,
    Timer,
    Gym,
    Gps,
    HealthConnect,
}

impl From<ActivityKind> for ActivityType {
    fn from(kind: ActivityKind) -> Self {
        match kind {
            ActivityKind::Gym => Self::Gym,
            ActivityKind::Running => Self::Running,
            ActivityKind::Walking => Self::Walking,
            ActivityKind::Cycling => Self::Cycling,
            ActivityKind::Swimming => Self::Swimming,
            ActivityKind::Other => Self::Other,
        }
    }
}

impl From<ActivityType> for ActivityKind {
    fn from(kind: ActivityType) -> Self {
        match kind {
            ActivityType::Gym => Self::Gym,
            ActivityType::Running => Self::Running,
            ActivityType::Walking => Self::Walking,
            ActivityType::Cycling => Self::Cycling,
            ActivityType::Swimming => Self::Swimming,
            ActivityType::Other => Self::Other,
        }
    }
}

impl From<DataSource> for SourceKind {
    fn from(source: DataSource) -> Self {
        match source {
            DataSource::Manual => Self::Manual,
            DataSource::Timer => Self::Timer,
            DataSource::Gym => Self::Gym,
            DataSource::Gps => Self::Gps,
            DataSource::HealthConnect => Self::HealthConnect,
        }
    }
}

/// Times are UTC milliseconds. A `null` metric is not available, which differs from zero.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CreateActivityRequest {
    pub activity_type: ActivityKind,
    pub title: Option<String>,
    pub started_at_ms: i64,
    pub ended_at_ms: i64,
    pub utc_offset_minutes: i32,
    pub active_ms: i64,
    pub distance_m: Option<f64>,
    pub notes: Option<String>,
    /// The planned workout that this fulfils.
    pub occurrence: Option<OccurrenceRef>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "Activity")]
pub struct ActivityDto {
    pub id: Uuid,
    pub activity_type: ActivityKind,
    pub source: SourceKind,
    pub session_type: Option<SessionType>,
    /// The app that supplied an imported activity.
    pub source_app: Option<String>,
    pub title: Option<String>,
    pub started_at_ms: i64,
    pub ended_at_ms: i64,
    pub utc_offset_minutes: i32,
    pub active_ms: i64,
    pub distance_m: Option<f64>,
    pub avg_heart_rate_bpm: Option<u16>,
    pub notes: Option<String>,
    /// Set when another record of the same activity is counted instead.
    pub superseded_by: Option<Uuid>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ListActivitiesRequest {
    /// Inclusive local dates, as `YYYY-MM-DD`.
    pub from_date: String,
    pub to_date: String,
    pub cursor: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum HealthAvailability {
    Available,
    UpdateRequired,
    Unavailable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum HealthDataType {
    Exercise,
    Steps,
    Distance,
    HeartRate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum HealthLink {
    NotConnected,
    NeedsPermission,
    Connected,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DeviceKind {
    Watch,
    Phone,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum OverlapChoice {
    Separate,
    Merge,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct HealthStatus {
    pub availability: HealthAvailability,
    pub link: HealthLink,
    pub granted: Vec<HealthDataType>,
    /// The last complete import.
    pub last_sync_ms: Option<i64>,
    pub last_sync_failed: bool,
    /// Still on this phone, also after disconnecting.
    pub imported_sessions: u32,
    pub imported_step_days: u32,
    /// Newest first, at most 10.
    pub sources: Vec<HealthSourceApp>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct HealthSourceApp {
    /// The name of the app, or of its package when the name is not known.
    pub name: String,
    /// From its newest session.
    pub device: Option<String>,
    pub device_kind: Option<DeviceKind>,
    pub sessions: u32,
    pub last_started_at_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HealthSyncRequest {
    /// Imported because the app was opened, not because the person asked.
    pub automatic: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HealthDisconnectRequest {
    pub delete_imported: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HealthStepsRequest {
    /// Inclusive local dates, at most 366 days.
    pub from_date: String,
    pub to_date: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct DailySteps {
    pub local_date: String,
    pub steps: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ActivityOriginRequest {
    pub activity_id: Uuid,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ActivityOrigin {
    /// `null` only when the source is not `HEALTH_CONNECT`.
    pub imported: Option<ImportedFrom>,
    /// Sessions that look like the same workout, by start time.
    pub same: Vec<OverlapItem>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ImportedFrom {
    pub app: String,
    pub device: Option<String>,
    pub device_kind: Option<DeviceKind>,
    pub imported_at_ms: i64,
    pub removed_at_source: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct OverlapItem {
    pub activity: ActivityDto,
    /// False: the person keeps them apart, or has not decided.
    pub merged: bool,
    /// This one is in the totals.
    pub counted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OverlapRequest {
    pub activity_id: Uuid,
    pub other_id: Uuid,
    pub choice: OverlapChoice,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HealthPermissionRequest {
    pub types: Vec<HealthDataType>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct SyncResult {
    pub added: u32,
    pub updated: u32,
    pub removed: u32,
    pub unchanged: u32,
    pub skipped: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RunState {
    Recording,
    Paused,
    Interrupted,
    Completed,
    Discarded,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ActiveRun {
    pub session_id: Uuid,
    pub state: RunState,
    pub started_at_ms: i64,
    pub active_ms: i64,
    /// `null` until there was a usable position.
    pub distance_m: Option<f64>,
    /// Average over the time with a signal.
    pub pace_s_per_km: Option<u32>,
    /// Over about the last 30 seconds. `null` while standing, paused or without a signal.
    pub current_pace_s_per_km: Option<u32>,
    pub has_signal: bool,
    /// Nothing was recorded. Not part of `active_ms`.
    pub gap_ms: i64,
    /// Part of `active_ms` without a usable position.
    pub no_signal_ms: i64,
    pub last_split: Option<RunSplit>,
    pub saved_points: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RunStartRequest {
    pub utc_offset_minutes: i32,
    /// The planned workout that this run is.
    pub occurrence: Option<OccurrenceRef>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RunRequest {
    pub session_id: Uuid,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_shape_is_stable() {
        let error: IpcError = ErrorCode::Offline.into();
        assert_eq!(
            serde_json::to_value(error).unwrap(),
            serde_json::json!({"code":"OFFLINE","messageKey":"error.offline","retryable":true,"fields":[]})
        );
        let error: IpcError = ValidationError { field: "title", reason: "tooLong" }.into();
        assert_eq!(
            serde_json::to_value(error).unwrap(),
            serde_json::json!({"code":"VALIDATION","messageKey":"error.validation","retryable":false,
                "fields":[{"field":"title","reason":"tooLong"}]})
        );
    }

    #[test]
    fn status_and_page_shape() {
        let status = AppStatus {
            app_version: "0.1.0".into(),
            schema_version: Some(1),
            session: SessionState::SignedOut,
            has_policy: false,
        };
        let page = Page { items: vec![status], next_cursor: None };
        assert_eq!(
            serde_json::to_value(page).unwrap(),
            serde_json::json!({"items":[{"appVersion":"0.1.0","schemaVersion":1,"session":"SIGNED_OUT",
                "hasPolicy":false}],
                "nextCursor":null})
        );
    }

    #[test]
    fn unknown_fields_are_refused() {
        let json = r#"{"sessionId":"00000000-0000-0000-0000-000000000000","extra":1}"#;
        assert!(serde_json::from_str::<RunRequest>(json).is_err());
    }
}
