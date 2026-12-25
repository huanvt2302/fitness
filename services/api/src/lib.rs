//! FitnessCircle API. Holds social data only; personal fitness records stay on phones.

pub mod auth;
pub mod config;
pub mod error;
pub mod media;
pub mod store;

use std::{sync::Arc, time::Duration};

use axum::{
    Router,
    http::Request,
    routing::{get, post},
};
use sqlx::PgPool;
use tower_http::trace::TraceLayer;

pub static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!("./migrations");

#[derive(Clone)]
pub struct App {
    pub db: PgPool,
    pub store: Option<store::Store>,
    pub verifier: Arc<auth::Verifier>,
}

pub fn router(app: App) -> Router {
    // The path is logged without its query. Headers and bodies are never logged.
    let trace = TraceLayer::new_for_http()
        .make_span_with(|request: &Request<_>| {
            tracing::info_span!("request", method = %request.method(), path = request.uri().path())
        })
        .on_response(|response: &axum::http::Response<_>, latency: Duration, _: &tracing::Span| {
            tracing::info!(status = response.status().as_u16(), ms = latency.as_millis() as u64, "done");
        });
    Router::new()
        .route("/health", get(health))
        .route("/api/v1/media/uploads", post(media::create_upload))
        .route("/api/v1/media/{id}/complete", post(media::complete))
        .route("/api/v1/posts/{post}/media/{media}", get(media::link))
        .fallback(|| async { error::ApiError::NotFound })
        .with_state(app)
        .layer(axum::extract::DefaultBodyLimit::max(64 * 1024))
        .layer(trace)
}

async fn health(
    axum::extract::State(app): axum::extract::State<App>,
) -> Result<&'static str, error::ApiError> {
    sqlx::query("SELECT 1").execute(&app.db).await?;
    Ok("ok")
}
