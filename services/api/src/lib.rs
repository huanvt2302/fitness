//! FitnessCircle API. Holds social data only; personal fitness records stay on phones.

pub mod account;
pub mod admin_site;
pub mod ai;
pub mod auth;
pub mod challenges;
pub mod config;
pub mod error;
pub mod events;
pub mod export;
pub mod groups;
pub mod interactions;
pub mod jobs;
pub mod limits;
pub mod media;
pub mod notifications;
pub mod pages;
pub mod people;
pub mod posts;
pub mod reports;
pub mod shared;
pub mod store;

use std::{sync::Arc, time::Duration};

use axum::{Router, extract::MatchedPath, http::Request, routing::get};
use sqlx::PgPool;
use tower_http::trace::TraceLayer;

pub static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!("./migrations");

#[derive(Clone)]
pub struct App {
    pub db: PgPool,
    pub store: Option<store::Store>,
    pub verifier: Arc<auth::Verifier>,
    pub limits: Arc<limits::Limits>,
    pub turns: Arc<media::Turns>,
    /// The address on the public pages. Without it they do not exist.
    pub contact: Option<Arc<str>>,
    pub ai: Arc<ai::Ai>,
    /// Without it the administration website does not exist.
    pub admin_site: Option<Arc<admin_site::AdminSite>>,
}

pub fn router(app: App) -> Router {
    // The route is logged and not the path, which can hold the ID of a person. Headers and bodies are never
    // logged.
    let trace = TraceLayer::new_for_http()
        .make_span_with(|request: &Request<_>| {
            let path = request.extensions().get::<MatchedPath>().map_or("unknown", MatchedPath::as_str);
            tracing::info_span!("request", method = %request.method(), path)
        })
        .on_response(|response: &axum::http::Response<_>, latency: Duration, _: &tracing::Span| {
            tracing::info!(status = response.status().as_u16(), ms = latency.as_millis() as u64, "done");
        })
        // Real failures are logged where they happen. A 503 can be expected (C6), so the status alone is no error.
        .on_failure(());
    Router::new()
        .route("/health", get(health))
        .nest(
            "/api/v1",
            people::routes()
                .merge(account::routes())
                .merge(media::routes())
                .merge(posts::routes())
                .merge(interactions::routes())
                .merge(reports::routes())
                .merge(export::routes())
                .merge(groups::routes())
                .merge(challenges::routes())
                .merge(events::routes())
                .merge(notifications::routes())
                .merge(ai::routes())
                .merge(pages::routes())
                .merge(admin_site::routes()),
        )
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
