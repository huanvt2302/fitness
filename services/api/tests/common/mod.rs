//! Shared by the API tests. They need the services in `compose.test.yml`. Each test gets its own database.
#![allow(clippy::unwrap_used, clippy::expect_used, dead_code)]

use std::sync::Arc;

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use fitness_api::{App, auth::Verifier, config::StorageConfig, router, store::Store};
use jsonwebtoken::{Algorithm, EncodingKey, Header, encode};
use p256::{elliptic_curve::sec1::ToSec1Point, pkcs8::EncodePrivateKey};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

pub const ISSUER: &str = "https://auth.test";
pub const NOW_OFFSET_HOUR: i64 = 3600;

pub fn key(seed: u8) -> p256::SecretKey {
    p256::SecretKey::from_slice(&[seed; 32]).unwrap()
}

pub fn token_with(seed: u8, claims: &Value) -> String {
    let der = key(seed).to_pkcs8_der().unwrap();
    let header = Header { kid: Some("test".into()), ..Header::new(Algorithm::ES256) };
    encode(&header, claims, &EncodingKey::from_ec_der(der.as_bytes())).unwrap()
}

pub fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64
}

pub fn claims(user: Uuid) -> Value {
    json!({ "sub": user, "aud": "authenticated", "iss": ISSUER, "exp": now() + NOW_OFFSET_HOUR,
        "amr": [{ "method": "password", "timestamp": now() }] })
}

pub fn token(user: Uuid) -> String {
    token_with(7, &claims(user))
}

pub fn store() -> Store {
    Store::new(&StorageConfig {
        endpoint: std::env::var("TEST_S3_ENDPOINT").unwrap_or_else(|_| "http://127.0.0.1:55900".into()),
        region: "us-east-1".into(),
        bucket: "media".into(),
        access_key: "test-access".into(),
        secret_key: "test-secret".into(),
    })
    .unwrap()
}

pub fn app(db: &PgPool) -> Router {
    let public = key(7).public_key().to_sec1_point(false);
    let part = |bytes: &[u8]| URL_SAFE_NO_PAD.encode(bytes);
    let jwks = json!({ "keys": [{ "kty": "EC", "crv": "P-256", "kid": "test", "alg": "ES256",
        "x": part(public.x().unwrap()), "y": part(public.y().unwrap()) }] });
    let verifier = Verifier::fixed(ISSUER, serde_json::from_value(jwks).unwrap());
    router(App { db: db.clone(), store: Some(store()), verifier: Arc::new(verifier), limits: Arc::default() })
}

pub async fn send(
    app: &Router,
    method: &str,
    path: &str,
    token: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut request = Request::builder().method(method).uri(path).header("content-type", "application/json");
    if let Some(token) = token {
        request = request.header("authorization", format!("Bearer {token}"));
    }
    let body = body.map_or(Body::empty(), |b| Body::from(b.to_string()));
    let response = app.clone().oneshot(request.body(body).unwrap()).await.unwrap();
    let status = response.status();
    let bytes = to_bytes(response.into_body(), 1 << 20).await.unwrap();
    (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

pub async fn person(db: &PgPool, name: &str) -> Uuid {
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO profiles (id, username, display_name, adult_confirmed_at, terms_version, terms_accepted_at)
         VALUES ($1, $2, $2, now(), 'test', now())",
    )
    .bind(id)
    .bind(name)
    .execute(db)
    .await
    .unwrap();
    id
}

pub async fn relate(db: &PgPool, a: Uuid, b: Uuid, status: &str) {
    sqlx::query("INSERT INTO friendships (user_low, user_high, requested_by, status) VALUES (LEAST($1,$2), GREATEST($1,$2), $1, $3)")
        .bind(a)
        .bind(b)
        .bind(status)
        .execute(db)
        .await
        .unwrap();
}

pub async fn block(db: &PgPool, blocker: Uuid, blocked: Uuid) {
    sqlx::query("INSERT INTO blocked_users (blocker_id, blocked_id) VALUES ($1, $2)")
        .bind(blocker)
        .bind(blocked)
        .execute(db)
        .await
        .unwrap();
}
