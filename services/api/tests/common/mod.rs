//! Shared by the API tests. They need the services in `compose.test.yml`. Each test gets its own database.
#![allow(clippy::unwrap_used, clippy::expect_used, dead_code)]

use std::sync::{
    Arc, Mutex,
    atomic::{AtomicUsize, Ordering},
};

use axum::{
    Router,
    body::{Body, Bytes, to_bytes},
    extract::State,
    http::{Method, Request, StatusCode},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use fitness_api::{
    App,
    admin_site::AdminSite,
    ai::{Ai, Secret},
    auth::Verifier,
    config::StorageConfig,
    router,
    store::Store,
};
use jsonwebtoken::{Algorithm, EncodingKey, Header, encode};
use p256::{elliptic_curve::sec1::ToSec1Point, pkcs8::EncodePrivateKey};
use serde_json::{Value, json};
use sqlx::PgPool;
use tokio::sync::Semaphore;
use tower::ServiceExt;
use uuid::Uuid;

pub const CONTACT: &str = "invented.contact@example.test";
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
        "amr": [{ "method": "oauth", "timestamp": now() }] })
}

pub fn token(user: Uuid) -> String {
    token_with(7, &claims(user))
}

pub fn storage_config() -> StorageConfig {
    StorageConfig {
        endpoint: std::env::var("TEST_S3_ENDPOINT").unwrap_or_else(|_| "http://127.0.0.1:55900".into()),
        public_endpoint: None,
        region: "us-east-1".into(),
        bucket: "media".into(),
        access_key: "test-access".into(),
        secret_key: "test-secret".into(),
    }
}

pub fn store() -> Store {
    Store::new(&storage_config()).unwrap()
}

/// Stands in for storage, to make it slow or broken, or to change something in the middle of a request.
pub struct FakeStorage {
    db: PgPool,
    url: String,
    /// The answer to every download.
    file: Vec<u8>,
    /// A download waits here until the test opens it.
    gate: Semaphore,
    /// Has a place for every upload until the test holds them.
    uploads: Semaphore,
    downloads: AtomicUsize,
    /// What happens for requests with this method: a change in the database, then this status.
    event: Mutex<Option<(Method, &'static str, StatusCode)>>,
}

impl FakeStorage {
    pub async fn start(db: &PgPool, file: Vec<u8>) -> Arc<Self> {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let storage = Arc::new(Self {
            db: db.clone(),
            url: format!("http://{}", listener.local_addr().unwrap()),
            file,
            gate: Semaphore::new(0),
            uploads: Semaphore::new(1000),
            downloads: AtomicUsize::new(0),
            event: Mutex::default(),
        });
        let router = Router::new().fallback(answer_as_storage).with_state(storage.clone());
        tokio::spawn(async move { axum::serve(listener, router).await });
        storage
    }

    pub fn open(&self) {
        self.gate.add_permits(1000);
    }

    /// From now on the API's own uploads wait for `open_uploads`.
    pub fn hold_uploads(&self) {
        assert_eq!(self.uploads.forget_permits(1000), 1000);
    }

    pub fn open_uploads(&self) {
        self.uploads.add_permits(1000);
    }

    pub fn downloads(&self) -> usize {
        self.downloads.load(Ordering::SeqCst)
    }

    pub fn on(&self, method: Method, sql: &'static str, status: StatusCode) {
        *self.event.lock().unwrap() = Some((method, sql, status));
    }

    pub fn store(&self) -> Store {
        Store::new(&StorageConfig { endpoint: self.url.clone(), ..storage_config() }).unwrap()
    }
}

async fn answer_as_storage(
    State(storage): State<Arc<FakeStorage>>,
    method: Method,
    _body: Bytes,
) -> (StatusCode, Vec<u8>) {
    let event = storage.event.lock().unwrap().clone();
    if let Some((_, sql, status)) = event.filter(|event| event.0 == method) {
        sqlx::raw_sql(sql).execute(&storage.db).await.unwrap();
        return (status, Vec::new());
    }
    if method != Method::GET {
        let _place = storage.uploads.acquire().await.unwrap();
        return (StatusCode::OK, Vec::new());
    }
    storage.downloads.fetch_add(1, Ordering::SeqCst);
    storage.gate.acquire().await.unwrap().forget();
    (StatusCode::OK, storage.file.clone())
}

pub fn app(db: &PgPool) -> Router {
    app_with(db, store())
}

pub fn app_with(db: &PgPool, store: Store) -> Router {
    app_of(db, Some(store))
}

pub fn app_without_store(db: &PgPool) -> Router {
    app_of(db, None)
}

fn app_of(db: &PgPool, store: Option<Store>) -> Router {
    app_with_ai(db, store, Ai::new(Some(Secret::new([9; 32])), None))
}

/// For tests that make their own [`App`].
pub fn no_ai() -> Arc<Ai> {
    Arc::new(Ai::new(None, None))
}

pub fn app_with_ai(db: &PgPool, store: Option<Store>, ai: Ai) -> Router {
    let public = key(7).public_key().to_sec1_point(false);
    let part = |bytes: &[u8]| URL_SAFE_NO_PAD.encode(bytes);
    let jwks = json!({ "keys": [{ "kty": "EC", "crv": "P-256", "kid": "test", "alg": "ES256",
        "x": part(public.x().unwrap()), "y": part(public.y().unwrap()) }] });
    let verifier = Verifier::fixed(ISSUER, serde_json::from_value(jwks).unwrap());
    router(App {
        db: db.clone(),
        store,
        verifier: Arc::new(verifier),
        limits: Arc::default(),
        turns: Arc::default(),
        contact: Some(CONTACT.into()),
        ai: Arc::new(ai),
        admin_site: AdminSite::new("dev-client", ISSUER).map(Arc::new),
    })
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

/// A group with its owner and people who have joined.
pub async fn group_of(db: &PgPool, owner: Uuid, others: &[Uuid]) -> Uuid {
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO groups (id, owner_id, name) VALUES ($1, $2, 'Runners')")
        .bind(id)
        .bind(owner)
        .execute(db)
        .await
        .unwrap();
    for member in others.iter().chain([&owner]) {
        sqlx::query(
            "INSERT INTO group_members (group_id, user_id, status, joined_at) VALUES ($1, $2, 'JOINED', now())",
        )
        .bind(id)
        .bind(member)
        .execute(db)
        .await
        .unwrap();
    }
    id
}

/// One request under `/api/v1`.
pub async fn ask(
    app: &Router,
    who: Uuid,
    method: &str,
    path: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    send(app, method, &format!("/api/v1{path}"), Some(&token(who)), body).await
}

/// The first wrong field and its reason.
pub fn reason(answer: &(StatusCode, Value)) -> (u16, String) {
    let first = &answer.1["fields"][0];
    let text = |name: &str| first[name].as_str().unwrap_or("-").to_owned();
    (answer.0.as_u16(), format!("{}/{}", text("field"), text("reason")))
}

/// Kinds of notifications, newest first.
pub async fn told(app: &Router, who: Uuid) -> Vec<String> {
    let (status, body) = ask(app, who, "GET", "/notifications", None).await;
    assert_eq!(status, 200, "{body}");
    body["items"].as_array().unwrap().iter().map(|item| item["kind"].as_str().unwrap().to_owned()).collect()
}
