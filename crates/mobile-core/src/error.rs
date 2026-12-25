use std::time::Duration;

use fitness_contracts::{ErrorCode, FieldError, IpcError, errors::expect_known};
use fitness_domain::ValidationError;
use fitness_domain::fitness::recorder::TransitionError;
use thiserror::Error;

use crate::health::HealthError;

/// Its text goes to the log, so it never holds what a person typed, a token or an address.
#[derive(Debug, Error)]
pub enum CoreError {
    #[error(transparent)]
    Validation(#[from] ValidationError),
    #[error("not found")]
    NotFound,
    /// Something in a group, while the group itself is still there.
    #[error("not found in the group")]
    ItemGone,
    #[error("conflict: {0}")]
    Conflict(&'static str),
    #[error("conflict in {0}: {1}")]
    ConflictIn(&'static str, &'static str),
    #[error(transparent)]
    Transition(#[from] TransitionError),
    #[error(transparent)]
    Health(#[from] HealthError),
    #[error("storage: {0}")]
    Storage(#[source] sqlx::Error),
    #[error("migration: {0}")]
    Migration(#[from] sqlx::migrate::MigrateError),
    #[error("file: {0}")]
    File(#[from] std::io::Error),
    #[error("secret storage failed")]
    Vault,
    #[error("stored data is not valid: {0}")]
    Corrupt(&'static str),
    #[error("not signed in")]
    Unauthenticated,
    /// Sign-in is not set up in this build, or not possible on this phone.
    #[error("not available: {0} {1}")]
    Unavailable(&'static str, &'static str),
    /// `maybe_sent` is false only when the request certainly did not reach the server.
    #[error("no connection")]
    Offline { maybe_sent: bool },
    /// The request to delete the `account` or its `content` may have been accepted.
    #[error("the deletion of the {0} is unanswered")]
    DeletionUnanswered(&'static str),
    #[error("too many requests")]
    RateLimited { wait: Option<Duration> },
    /// An answer in the API's own error format.
    #[error("refused with status {status}")]
    Refused { status: u16, code: ErrorCode, fields: Vec<FieldError> },
    #[error("unexpected answer: {0}")]
    Unexpected(&'static str),
    /// About the file with all records: `busy`, `gone`, `full` or `notSaved`.
    #[error("transfer: {0}")]
    Transfer(&'static str),
}

impl From<sqlx::Error> for CoreError {
    fn from(error: sqlx::Error) -> Self {
        match error {
            // Only signing out closes a database. A command that was still using it learns just that.
            sqlx::Error::PoolClosed => Self::Unauthenticated,
            error => Self::Storage(error),
        }
    }
}

impl CoreError {
    #[must_use]
    pub fn is_offline(&self) -> bool {
        matches!(self, Self::Offline { .. })
    }

    /// Whether a change may have been made although it failed, because its answer was lost or useless.
    pub(crate) fn is_unclear(&self) -> bool {
        match self {
            Self::Offline { maybe_sent } => *maybe_sent,
            Self::Refused { status, .. } => *status >= 500,
            Self::Unexpected(_) => true,
            _ => false,
        }
    }

    /// The change was based on an older state, so only what makes something narrower was saved.
    pub(crate) fn is_outdated(&self) -> bool {
        self.names("wordsRevision", "outdated") || self.names("privacyRevision", "outdated")
    }

    pub(crate) fn status(&self) -> Option<u16> {
        match self {
            Self::Refused { status, .. } => Some(*status),
            _ => None,
        }
    }

    pub(crate) fn names(&self, field: &str, reason: &str) -> bool {
        matches!(self, Self::Refused { fields, .. }
            if fields.iter().any(|f| f.field == field && f.reason == reason))
    }
}

fn with_field(code: ErrorCode, field: &str, reason: &str) -> IpcError {
    expect_known(field, reason);
    IpcError {
        fields: vec![FieldError { field: field.to_owned(), reason: reason.to_owned() }],
        ..code.into()
    }
}

impl From<&CoreError> for IpcError {
    fn from(error: &CoreError) -> Self {
        match error {
            CoreError::Validation(e) => with_field(ErrorCode::Validation, e.field, e.reason),
            CoreError::NotFound => ErrorCode::NotFound.into(),
            CoreError::ItemGone => with_field(ErrorCode::NotFound, "item", "gone"),
            CoreError::Conflict(_) | CoreError::Transition(_) => ErrorCode::Conflict.into(),
            CoreError::ConflictIn(field, reason) => with_field(ErrorCode::Conflict, field, reason),
            CoreError::Health(HealthError::PermissionDenied) => ErrorCode::PermissionDenied.into(),
            CoreError::Health(HealthError::Unavailable) => {
                with_field(ErrorCode::CapabilityUnavailable, "healthConnect", "unavailable")
            }
            CoreError::Health(HealthError::NoStore) => {
                with_field(ErrorCode::CapabilityUnavailable, "healthConnect", "noStore")
            }
            CoreError::Unavailable(field, reason) => {
                with_field(ErrorCode::CapabilityUnavailable, field, reason)
            }
            CoreError::Storage(_) | CoreError::Migration(_) | CoreError::File(_) | CoreError::Vault => {
                ErrorCode::Storage.into()
            }
            CoreError::Transfer(reason) => {
                let code = match *reason {
                    "busy" => ErrorCode::Conflict,
                    "gone" => ErrorCode::NotFound,
                    _ => ErrorCode::Storage,
                };
                with_field(code, "transfer", reason)
            }
            CoreError::Unauthenticated => ErrorCode::Unauthenticated.into(),
            CoreError::Offline { .. } => ErrorCode::Offline.into(),
            CoreError::DeletionUnanswered(what) => with_field(ErrorCode::Offline, what, "maybeDeleted"),
            CoreError::RateLimited { .. } => ErrorCode::RateLimited.into(),
            CoreError::Refused { code, fields, .. } => Self { fields: fields.clone(), ..Self::from(*code) },
            CoreError::Health(HealthError::Failed) | CoreError::Corrupt(_) | CoreError::Unexpected(_) => {
                ErrorCode::Internal.into()
            }
        }
    }
}

impl From<CoreError> for IpcError {
    fn from(error: CoreError) -> Self {
        (&error).into()
    }
}
