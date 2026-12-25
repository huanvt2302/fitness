//! Posts and the feed.

use axum::Router;

use crate::App;

pub fn routes() -> Router<App> {
    Router::new()
}
