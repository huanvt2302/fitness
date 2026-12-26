//! Needs the services in `compose.test.yml`. One test only, because it takes over the log of the program.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::{
    io::Write,
    sync::{Arc, Mutex},
};

use axum::{Json, Router, http::StatusCode};
use common::*;
use fitness_api::ai::{Ai, Secret, cli};
use serde_json::json;
use sqlx::PgPool;

const KEY: &str = "invented-key-1234567890";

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

/// Also at the most talkative level, which no build uses, and when the provider repeats the request.
#[sqlx::test(migrations = "./migrations")]
async fn neither_values_nor_keys_reach_the_log(db: PgPool) {
    let lines = Lines::default();
    let writer = lines.clone();
    tracing_subscriber::fmt()
        .json()
        .with_max_level(tracing::Level::DEBUG)
        .with_writer(move || writer.clone())
        .init();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let refuse =
        async |body: String| (StatusCode::BAD_REQUEST, Json(json!({ "you sent": body, "key": KEY })));
    tokio::spawn(async move { axum::serve(listener, Router::new().fallback(refuse)).await });

    let app = app_with_ai(&db, None, Ai::new(Some(Secret::new([3; 32])), Some(address)));
    let me = person(&db, "viewer").await;
    cli(&db, &["grant-admin".into(), me.to_string()]).await.unwrap();
    let settings = json!({ "isOn": true, "provider": "ANTHROPIC", "address": "", "model": "model-1", "apiKey": KEY,
        "dailyLimit": 10 });
    assert_eq!(ask(&app, me, "PUT", "/admin/ai", Some(settings)).await.0, 200);
    let body = json!({ "service": "Anthropic", "language": "VI", "profile": { "heightCm": 171, "weightG": 65_500,
        "goal": "MUSCLE", "level": "BEGINNER", "equipment": "DUMBBELLS", "minutes": 45, "weekdays": [1, 4] } });
    assert_eq!(ask(&app, me, "POST", "/ai/plan", Some(body)).await.0, 503);

    let text = String::from_utf8(lines.0.lock().unwrap().clone()).unwrap();
    assert!(
        text.contains("the AI service refused a request") && text.contains("AI settings changed"),
        "{text}"
    );
    for private in ["invented-key", "65.5", "65500", "goblet-squat", "build muscle"] {
        assert_eq!(text.lines().find(|line| line.contains(private)), None, "{private}");
    }
}
