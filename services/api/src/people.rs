//! Profiles, search, friends, close friends, blocks and invites.

use axum::Router;

use crate::App;

pub fn routes() -> Router<App> {
    Router::new()
}
