use fitness_contracts::{ErrorCode, IpcError};
use fitness_domain::ValidationError;
use fitness_domain::fitness::recorder::TransitionError;
use thiserror::Error;

use crate::health::HealthError;

#[derive(Debug, Error)]
pub enum CoreError {
    #[error(transparent)]
    Validation(#[from] ValidationError),
    #[error("not found")]
    NotFound,
    #[error("conflict: {0}")]
    Conflict(&'static str),
    #[error(transparent)]
    Transition(#[from] TransitionError),
    #[error(transparent)]
    Health(#[from] HealthError),
    #[error("storage: {0}")]
    Storage(#[from] sqlx::Error),
    #[error("migration: {0}")]
    Migration(#[from] sqlx::migrate::MigrateError),
    #[error("file: {0}")]
    File(#[from] std::io::Error),
    #[error("stored data is not valid: {0}")]
    Corrupt(&'static str),
}

impl From<CoreError> for IpcError {
    fn from(error: CoreError) -> Self {
        match error {
            CoreError::Validation(e) => e.into(),
            CoreError::NotFound => ErrorCode::NotFound.into(),
            CoreError::Conflict(_) | CoreError::Transition(_) => ErrorCode::Conflict.into(),
            CoreError::Health(HealthError::PermissionDenied) => ErrorCode::PermissionDenied.into(),
            CoreError::Health(HealthError::Unavailable) => ErrorCode::CapabilityUnavailable.into(),
            CoreError::Storage(_) | CoreError::Migration(_) | CoreError::File(_) => ErrorCode::Storage.into(),
            CoreError::Health(HealthError::Failed) | CoreError::Corrupt(_) => ErrorCode::Internal.into(),
        }
    }
}
