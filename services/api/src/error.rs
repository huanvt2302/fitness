use axum::{
    Json,
    extract::rejection::JsonRejection,
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use fitness_contracts::{ErrorCode, FieldError, rest::Problem};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ApiError {
    #[error("not signed in")]
    Unauthenticated,
    /// Also used when access is denied, so that an answer never reveals that something exists.
    #[error("not found")]
    NotFound,
    #[error("conflict")]
    Conflict,
    #[error("too large")]
    TooLarge,
    #[error("malformed request")]
    Malformed,
    #[error("invalid {0}: {1}")]
    Invalid(&'static str, &'static str),
    #[error("not configured")]
    Unavailable,
    #[error("database: {0}")]
    Database(#[from] sqlx::Error),
    #[error("storage: {0}")]
    Storage(String),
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
            Self::Conflict => (StatusCode::CONFLICT, ErrorCode::Conflict),
            Self::TooLarge => (StatusCode::PAYLOAD_TOO_LARGE, ErrorCode::Validation),
            Self::Malformed => (StatusCode::BAD_REQUEST, ErrorCode::Validation),
            Self::Invalid(..) => (StatusCode::UNPROCESSABLE_ENTITY, ErrorCode::Validation),
            Self::Unavailable => (StatusCode::SERVICE_UNAVAILABLE, ErrorCode::CapabilityUnavailable),
            Self::Database(_) | Self::Storage(_) => {
                tracing::error!(error = %self, "request failed");
                (StatusCode::INTERNAL_SERVER_ERROR, ErrorCode::Internal)
            }
        };
        let fields = match &self {
            Self::Invalid(field, reason) => {
                vec![FieldError { field: (*field).to_owned(), reason: (*reason).to_owned() }]
            }
            _ => Vec::new(),
        };
        let title = status.canonical_reason().unwrap_or("Error").to_owned();
        let problem = Problem { title, status: status.as_u16(), code, fields };
        (status, [(header::CONTENT_TYPE, "application/problem+json")], Json(problem)).into_response()
    }
}
