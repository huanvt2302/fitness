//! Needs the services in `compose.test.yml`. One test only, because it takes over the log of the program.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::{
    io::Write,
    sync::{Arc, Mutex},
};

use common::*;
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

#[derive(Clone, Default)]
struct Lines(Arc<Mutex<Vec<u8>>>);

impl Write for Lines {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// A line that names people would outlive their account, and tell whom someone blocked.
#[sqlx::test(migrations = "./migrations")]
async fn requests_are_logged_without_ids_or_text(db: PgPool) {
    let lines = Lines::default();
    let writer = lines.clone();
    tracing_subscriber::fmt()
        .json()
        .with_max_level(tracing::Level::INFO)
        .with_writer(move || writer.clone())
        .init();
    let app = app(&db);
    let (me, other) = (person(&db, "viewer").await, person(&db, "other").await);
    relate(&db, me, other, "ACCEPTED").await;
    let token = token(me);
    for (method, path, status, logged) in [
        ("PUT", format!("/api/v1/close-friends/{other}"), 200, "/api/v1/close-friends/{id}"),
        ("GET", format!("/api/v1/users?query={other}"), 422, "/api/v1/users"),
        ("DELETE", format!("/api/v1/friends/{other}"), 200, "/api/v1/friends/{id}"),
        ("PUT", format!("/api/v1/blocks/{other}"), 200, "/api/v1/blocks/{id}"),
        ("GET", format!("/api/v1/posts/{other}/media/{other}"), 404, "/api/v1/posts/{post}/media/{media}"),
        ("GET", format!("/api/v1/blocks/{other}"), 405, "/api/v1/blocks/{id}"),
        ("GET", format!("/api/v1/blocks/{other}/more"), 404, "unknown"),
        ("GET", format!("/{other}"), 404, "unknown"),
        ("GET", "/health".to_owned(), 200, "/health"),
    ] {
        lines.0.lock().unwrap().clear();
        assert_eq!(send(&app, method, &path, Some(&token), None).await.0.as_u16(), status, "{path}");
        let text = String::from_utf8(lines.0.lock().unwrap().clone()).unwrap();
        let line: serde_json::Value = serde_json::from_str(text.trim()).expect("one line");
        assert_eq!((&line["span"]["method"], &line["span"]["path"]), (&json!(method), &json!(logged)));
        assert_eq!(line["fields"]["status"], json!(status));
        for id in [me, other].map(|id: Uuid| id.to_string()) {
            assert!(!text.contains(&id), "{text}");
        }
    }
}
