//! Needs the services in `compose.test.yml`. One test only, because it takes over the log of the program.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::{
    io::Write,
    sync::{Arc, Mutex},
};

use common::*;
use fitness_api::{
    auth::AuthAdmin,
    config::{AuthAdminConfig, StorageConfig},
    jobs::Worker,
    store::Store,
};
use image::{ExtendedColorType, ImageEncoder, codecs::jpeg::JpegEncoder};
use serde_json::{Value, json};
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

/// Nothing listens there.
const NOWHERE: &str = "http://127.0.0.1:9";

async fn work_off(db: &PgPool, store: Store) {
    let admin = AuthAdminConfig { url: NOWHERE.into(), token: "secret-admin-token".into() };
    let worker = Worker::new(db.clone(), Some(store), Some(AuthAdmin::new(&admin).unwrap()), None);
    for _ in 0..2 {
        sqlx::raw_sql("UPDATE jobs SET run_after = now(), created_at = now() - interval '2 hours'")
            .execute(db)
            .await
            .unwrap();
        worker.tick().await;
    }
}

/// Successful, refused and failing requests, and the jobs after them, with an email address in every text.
#[sqlx::test(migrator = "fitness_api::MIGRATOR")]
async fn the_log_of_a_whole_visit_holds_nothing_personal(db: PgPool) {
    let lines = Lines::default();
    let writer = lines.clone();
    tracing_subscriber::fmt()
        .json()
        .with_max_level(tracing::Level::INFO)
        .with_writer(move || writer.clone())
        .init();
    let app = app(&db);
    let (me, other) = (Uuid::new_v4(), Uuid::new_v4());
    let tokens = [me, other].map(|id| {
        let mut claims = claims(id);
        claims["email"] = json!("secret.person@example.test");
        token_with(7, &claims)
    });
    let call = async |who: usize, method: &str, path: &str, body: Option<Value>, status: u16| {
        let answer = send(&app, method, &format!("/api/v1{path}"), Some(&tokens[who]), body).await;
        assert_eq!(answer.0.as_u16(), status, "{method} {path} {}", answer.1);
        answer.1
    };
    let profile = |username: &str| {
        json!({ "username": username, "displayName": "Secret Person", "adultConfirmed": true,
            "termsVersion": fitness_domain::social::TERMS_VERSION })
    };
    call(0, "POST", "/me", Some(profile("secret.one")), 200).await;
    call(1, "POST", "/me", Some(profile("secret.one")), 409).await;
    call(1, "POST", "/me", Some(profile("secret.two")), 200).await;
    let bio = json!({ "wordsRevision": 1, "bio": "secret bio, secret.person@example.test" });
    call(0, "PATCH", "/me", Some(bio), 200).await;
    call(0, "GET", "/users?query=secret.two", None, 200).await;
    let invite = call(0, "POST", "/invites", None, 200).await;
    let code = invite["code"].as_str().expect("a code").to_owned();
    call(1, "POST", "/invites/accept", Some(json!({ "code": code })), 200).await;

    let mut picture = Vec::new();
    JpegEncoder::new(&mut picture).write_image(&[90; 300], 10, 10, ExtendedColorType::Rgb8).unwrap();
    let (media, post, comment) = (Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4());
    let upload = json!({ "id": media, "contentType": "image/jpeg", "byteSize": picture.len() });
    let link = call(0, "POST", "/media/uploads", Some(upload), 201).await;
    let link = link["url"].as_str().unwrap().to_owned();
    let request = reqwest::Client::new().put(&link).header("content-type", "image/jpeg").body(picture);
    assert!(request.send().await.unwrap().status().is_success());
    call(0, "POST", &format!("/media/{media}/complete"), None, 200).await;
    let body =
        json!({ "id": post, "mediaIds": [media], "caption": "secret caption", "visibility": "FRIENDS" });
    call(0, "POST", "/posts", Some(body), 201).await;
    call(1, "GET", "/feed", None, 200).await;
    call(1, "GET", &format!("/posts/{post}/media/{media}"), None, 200).await;
    let body = json!({ "id": comment, "body": "secret comment, secret.person@example.test" });
    call(1, "POST", &format!("/posts/{post}/comments"), Some(body), 201).await;
    call(1, "PUT", &format!("/posts/{post}/reaction"), Some(json!({ "kind": "FIRE" })), 200).await;
    let report =
        json!({ "targetKind": "POST", "targetId": post, "reason": "OTHER", "details": "secret details" });
    call(1, "POST", "/reports", Some(report), 204).await;
    let malformed = json!({ "body": "secret comment", "secret field": 1 });
    call(1, "POST", &format!("/posts/{post}/comments"), Some(malformed), 400).await;
    call(
        0,
        "PATCH",
        &format!("/posts/{post}"),
        Some(json!({ "wordsRevision": 1, "caption": "secret".repeat(500) })),
        422,
    )
    .await;
    call(0, "PUT", &format!("/blocks/{other}"), None, 200).await;
    let refused = send(&app, "GET", "/api/v1/me", Some("secret-broken-token"), None).await;
    assert_eq!(refused.0.as_u16(), 401);

    for part in ["COMMENTS", "REACTIONS", "HIDDEN_POSTS", "REPORTS", "ACCOUNT"] {
        call(1, "GET", &format!("/me/export?part={part}"), None, 200).await;
    }
    call(1, "GET", "/pages/delete-account?from=secret", None, 200).await;

    // Failing storage, database and sign-in service.
    let no_storage = Store::new(&StorageConfig { endpoint: NOWHERE.into(), ..storage_config() }).unwrap();
    let broken = app_with(&db, no_storage.clone());
    let waiting = Uuid::new_v4();
    let upload = json!({ "id": waiting, "contentType": "image/jpeg", "byteSize": 9 });
    call(0, "POST", "/media/uploads", Some(upload), 201).await;
    let path = format!("/api/v1/media/{waiting}/complete");
    assert_eq!(send(&broken, "POST", &path, Some(&tokens[0]), None).await.0.as_u16(), 500);
    sqlx::raw_sql("ALTER TABLE comments ADD CONSTRAINT refuse CHECK (body NOT LIKE '%refused%')")
        .execute(&db)
        .await
        .unwrap();
    let body = json!({ "id": Uuid::new_v4(), "body": "secret refused" });
    call(0, "POST", &format!("/posts/{post}/comments"), Some(body), 500).await;
    call(0, "DELETE", "/me/content", None, 204).await;
    work_off(&db, no_storage).await;
    for who in [0, 1] {
        call(who, "POST", "/me/deletion", None, 204).await;
    }
    work_off(&db, store()).await;

    // An expected 503: this server has no storage.
    let token = token(person(&db, "third").await);
    let upload = json!({ "id": Uuid::new_v4(), "contentType": "image/jpeg", "byteSize": 9 });
    let answer =
        send(&app_without_store(&db), "POST", "/api/v1/media/uploads", Some(&token), Some(upload)).await;
    assert_eq!(answer.0.as_u16(), 503);

    let text = String::from_utf8(lines.0.lock().unwrap().clone()).unwrap();
    assert!(text.contains(r#""status":503"#), "{text}");
    // Only what the API itself calls a failure is an error, and it is reported once.
    for line in text.lines().filter(|line| line.contains(r#""level":"ERROR""#)) {
        assert!(line.contains("request failed") || line.contains("a job failed"), "{line}");
    }
    // The failures were really recorded.
    for expected in ["request failed", "a job failed", "/api/v1/me/deletion"] {
        assert!(text.contains(expected), "{expected}\n{text}");
    }
    let ids = [me, other, media, post, comment, waiting].map(|id| id.to_string());
    let known = ["secret", "Secret", "example.test", "X-Amz", "Bearer", "eyJ", code.as_str(), CONTACT];
    for secret in
        known.into_iter().chain(ids.iter().map(String::as_str)).chain(tokens.iter().map(String::as_str))
    {
        let line = text.lines().find(|line| line.contains(secret));
        assert_eq!(line, None, "{secret}");
    }
}
