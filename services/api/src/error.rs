use axum::{
    Json,
    extract::rejection::JsonRejection,
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use fitness_contracts::{ErrorCode, FieldError, errors::expect_known, rest::Problem};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ApiError {
    #[error("not signed in")]
    Unauthenticated,
    /// Also used when access is denied, so that an answer never reveals that something exists.
    #[error("not found")]
    NotFound,
    /// The person may see it but not change it, or must sign in again first.
    #[error("not allowed")]
    Forbidden,
    #[error("sign in again")]
    SignInAgain,
    #[error("conflict")]
    Conflict,
    #[error("conflict in {0}: {1}")]
    ConflictIn(&'static str, &'static str),
    /// Which parts of a change were based on an older state than the current one. Only the
    /// part that makes something narrower was saved.
    #[error("outdated")]
    Outdated { words: bool, privacy: bool },
    #[error("too many requests")]
    RateLimited { retry_after_seconds: u64 },
    #[error("too many pictures are waiting")]
    Busy,
    #[error("too large")]
    TooLarge,
    #[error("malformed request")]
    Malformed,
    #[error("invalid {0}: {1}")]
    Invalid(&'static str, &'static str),
    /// Why the AI coach has no answer.
    #[error("AI: {0}")]
    Ai(&'static str),
    #[error("not configured")]
    Unavailable,
    #[error("database: {0}")]
    Database(#[from] sqlx::Error),
    #[error("storage: {0}")]
    Storage(String),
}

impl From<fitness_domain::ValidationError> for ApiError {
    fn from(error: fitness_domain::ValidationError) -> Self {
        Self::Invalid(error.field, error.reason)
    }
}

impl From<JsonRejection> for ApiError {
    fn from(rejection: JsonRejection) -> Self {
        if rejection.status() == StatusCode::PAYLOAD_TOO_LARGE { Self::TooLarge } else { Self::Malformed }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, code) = match &self {
            Self::Unauthenticated => (StatusCode::UNAUTHORIZED, ErrorCode::Unauthenticated),
            Self::NotFound => (StatusCode::NOT_FOUND, ErrorCode::NotFound),
            Self::Forbidden => (StatusCode::FORBIDDEN, ErrorCode::NotFound),
            Self::SignInAgain => (StatusCode::FORBIDDEN, ErrorCode::Unauthenticated),
            Self::RateLimited { .. } => (StatusCode::TOO_MANY_REQUESTS, ErrorCode::RateLimited),
            // Not CAPABILITY_UNAVAILABLE, after which the phone gives up for good.
            Self::Busy => (StatusCode::SERVICE_UNAVAILABLE, ErrorCode::RateLimited),
            Self::Conflict | Self::ConflictIn(..) | Self::Outdated { .. } => {
                (StatusCode::CONFLICT, ErrorCode::Conflict)
            }
            Self::TooLarge => (StatusCode::PAYLOAD_TOO_LARGE, ErrorCode::Validation),
            Self::Malformed => (StatusCode::BAD_REQUEST, ErrorCode::Validation),
            Self::Invalid(..) => (StatusCode::UNPROCESSABLE_ENTITY, ErrorCode::Validation),
            Self::Unavailable | Self::Ai(_) => {
                (StatusCode::SERVICE_UNAVAILABLE, ErrorCode::CapabilityUnavailable)
            }
            Self::Database(_) | Self::Storage(_) => {
                tracing::error!(error = %self, "request failed");
                (StatusCode::INTERNAL_SERVER_ERROR, ErrorCode::Internal)
            }
        };
        let named = |field: &str, reason: &str| {
            expect_known(field, reason);
            FieldError { field: field.to_owned(), reason: reason.to_owned() }
        };
        let fields = match &self {
            Self::Invalid(field, reason) | Self::ConflictIn(field, reason) => vec![named(field, reason)],
            Self::Ai(reason) => vec![named("ai", reason)],
            Self::Outdated { words, privacy } => {
                let parts = [(*words, "wordsRevision"), (*privacy, "privacyRevision")];
                parts.into_iter().filter(|part| part.0).map(|part| named(part.1, "outdated")).collect()
            }
            _ => Vec::new(),
        };
        let title = status.canonical_reason().unwrap_or("Error").to_owned();
        let problem = Problem { title, status: status.as_u16(), code, fields };
        let mut response =
            (status, [(header::CONTENT_TYPE, "application/problem+json")], Json(problem)).into_response();
        let wait = match self {
            Self::RateLimited { retry_after_seconds } => Some(retry_after_seconds),
            Self::Busy => Some(5),
            _ => None,
        };
        if let Some(seconds) = wait {
            response.headers_mut().insert(header::RETRY_AFTER, seconds.into());
        }
        response
    }
}
