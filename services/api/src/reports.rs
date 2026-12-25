//! Reports about people, posts and comments.

use axum::Router;

use crate::App;

pub fn routes() -> Router<App> {
    Router::new()
}
