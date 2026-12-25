//! Needs the services in `compose.test.yml`. Each test gets its own empty database.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::{sync::Arc, time::Duration};

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use fitness_api::{App, auth::Verifier, config::StorageConfig, router, store::Store};
use image::{ExtendedColorType, ImageEncoder, codecs::jpeg::JpegEncoder};
use jsonwebtoken::{Algorithm, EncodingKey, Header, encode};
use p256::{elliptic_curve::sec1::ToSec1Point, pkcs8::EncodePrivateKey};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

const ISSUER: &str = "https://auth.test";
const NOW_OFFSET_HOUR: i64 = 3600;

fn key(seed: u8) -> p256::SecretKey {
    p256::SecretKey::from_slice(&[seed; 32]).unwrap()
}

fn token_with(seed: u8, claims: &Value) -> String {
    let der = key(seed).to_pkcs8_der().unwrap();
    let header = Header { kid: Some("test".into()), ..Header::new(Algorithm::ES256) };
    encode(&header, claims, &EncodingKey::from_ec_der(der.as_bytes())).unwrap()
}

fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64
}

fn claims(user: Uuid) -> Value {
    json!({ "sub": user, "aud": "authenticated", "iss": ISSUER, "exp": now() + NOW_OFFSET_HOUR })
}

fn token(user: Uuid) -> String {
    token_with(7, &claims(user))
}

fn store() -> Store {
    Store::new(&StorageConfig {
        endpoint: std::env::var("TEST_S3_ENDPOINT").unwrap_or_else(|_| "http://127.0.0.1:55900".into()),
        region: "us-east-1".into(),
        bucket: "media".into(),
        access_key: "test-access".into(),
        secret_key: "test-secret".into(),
    })
    .unwrap()
}

fn app(db: &PgPool) -> Router {
    let public = key(7).public_key().to_sec1_point(false);
    let part = |bytes: &[u8]| URL_SAFE_NO_PAD.encode(bytes);
    let jwks = json!({ "keys": [{ "kty": "EC", "crv": "P-256", "kid": "test", "alg": "ES256",
        "x": part(public.x().unwrap()), "y": part(public.y().unwrap()) }] });
    let verifier = Verifier::fixed(ISSUER, serde_json::from_value(jwks).unwrap());
    router(App { db: db.clone(), store: Some(store()), verifier: Arc::new(verifier) })
}

async fn send(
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

async fn person(db: &PgPool, name: &str) -> Uuid {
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

async fn relate(db: &PgPool, a: Uuid, b: Uuid, status: &str) {
    sqlx::query("INSERT INTO friendships (user_low, user_high, requested_by, status) VALUES (LEAST($1,$2), GREATEST($1,$2), $1, $3)")
        .bind(a)
        .bind(b)
        .bind(status)
        .execute(db)
        .await
        .unwrap();
}

async fn block(db: &PgPool, blocker: Uuid, blocked: Uuid) {
    sqlx::query("INSERT INTO blocked_users (blocker_id, blocked_id) VALUES ($1, $2)")
        .bind(blocker)
        .bind(blocked)
        .execute(db)
        .await
        .unwrap();
}

/// A synthetic picture. The EXIF part says "rotate a quarter turn" and holds invented GPS data.
fn picture(width: u32, height: u32) -> Vec<u8> {
    let pixels: Vec<u8> = (0..width * height).flat_map(|n| [(n % 251) as u8, 90, 160]).collect();
    let mut jpeg = Vec::new();
    JpegEncoder::new(&mut jpeg).write_image(&pixels, width, height, ExtendedColorType::Rgb8).unwrap();
    let mut tiff = b"II*\0\x08\0\0\0".to_vec();
    tiff.extend(2u16.to_le_bytes());
    // Orientation = 6, then a pointer to the GPS part.
    for (tag, kind, count, value) in [(0x0112u16, 3u16, 1u32, 6u32), (0x8825, 4, 1, 38)] {
        tiff.extend(tag.to_le_bytes());
        tiff.extend(kind.to_le_bytes());
        tiff.extend(count.to_le_bytes());
        tiff.extend(value.to_le_bytes());
    }
    tiff.extend([0; 4]);
    // GPSLatitudeRef = "N", and a marker that is easy to search for.
    tiff.extend([1, 0, 1, 0, 2, 0, 2, 0, 0, 0, b'N', 0, 0, 0, 0, 0, 0, 0]);
    tiff.extend(b"GPS-MARKER-12.3456");
    let mut exif = b"Exif\0\0".to_vec();
    exif.extend(tiff);
    let mut out = jpeg[..2].to_vec();
    out.extend([0xff, 0xe1]);
    out.extend((exif.len() as u16 + 2).to_be_bytes());
    out.extend(exif);
    out.extend(&jpeg[2..]);
    out
}

fn contains(bytes: &[u8], text: &[u8]) -> bool {
    bytes.windows(text.len()).any(|w| w == text)
}

async fn put(url: &str, content_type: &str, bytes: Vec<u8>) -> u16 {
    let request = reqwest::Client::new().put(url).header("content-type", content_type).body(bytes);
    request.send().await.unwrap().status().as_u16()
}

async fn fetch(url: &str) -> (u16, Vec<u8>) {
    let response = reqwest::get(url).await.unwrap();
    (response.status().as_u16(), response.bytes().await.unwrap().to_vec())
}

async fn ask_upload(app: &Router, user: Uuid, id: Uuid, size: usize) -> (StatusCode, Value) {
    let body = json!({ "id": id, "contentType": "image/jpeg", "byteSize": size });
    send(app, "POST", "/api/v1/media/uploads", Some(&token(user)), Some(body)).await
}

async fn upload(app: &Router, user: Uuid, bytes: Vec<u8>) -> (Uuid, StatusCode, Value) {
    let id = Uuid::new_v4();
    let (status, link) = ask_upload(app, user, id, bytes.len()).await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(put(link["url"].as_str().unwrap(), "image/jpeg", bytes).await, 200);
    let (status, body) =
        send(app, "POST", &format!("/api/v1/media/{id}/complete"), Some(&token(user)), None).await;
    (id, status, body)
}

async fn publish(db: &PgPool, author: Uuid, media: Uuid, visibility: &str) -> Uuid {
    let post = Uuid::new_v4();
    sqlx::query("INSERT INTO posts (id, author_id, visibility) VALUES ($1, $2, $3)")
        .bind(post)
        .bind(author)
        .bind(visibility)
        .execute(db)
        .await
        .unwrap();
    sqlx::query("UPDATE post_media SET post_id = $1 WHERE id = $2")
        .bind(post)
        .bind(media)
        .execute(db)
        .await
        .unwrap();
    post
}

#[sqlx::test(migrations = "./migrations")]
async fn only_permitted_people_get_a_link(db: PgPool) {
    let app = app(&db);
    let author = person(&db, "author").await;
    let mut viewers = vec![("author", author)];
    for name in ["friend", "close", "pending", "declined", "stranger", "blocked", "blocker", "former_close"] {
        viewers.push((name, person(&db, name).await));
    }
    let id = |name: &str| viewers.iter().find(|v| v.0 == name).unwrap().1;
    for name in ["friend", "close", "blocked", "blocker"] {
        relate(&db, author, id(name), "ACCEPTED").await;
    }
    relate(&db, author, id("pending"), "PENDING").await;
    relate(&db, author, id("declined"), "DECLINED").await;
    // Blocked people stay on the lists, so that the block itself is what refuses them.
    for name in ["close", "former_close", "blocked", "blocker"] {
        sqlx::query("INSERT INTO close_friends (owner_id, member_id) VALUES ($1, $2)")
            .bind(author)
            .bind(id(name))
            .execute(&db)
            .await
            .unwrap();
    }
    block(&db, author, id("blocked")).await;
    block(&db, id("blocker"), author).await;

    let (media, status, info) = upload(&app, author, picture(40, 20)).await;
    assert_eq!(status, StatusCode::OK, "{info}");
    let unattached = format!("/api/v1/posts/{}/media/{media}", Uuid::new_v4());
    assert_eq!(send(&app, "GET", &unattached, Some(&token(author)), None).await.0, StatusCode::NOT_FOUND);

    for (visibility, allowed) in [
        ("ONLY_ME", &["author"][..]),
        ("FRIENDS", &["author", "friend", "close"]),
        ("CLOSE_FRIENDS", &["author", "close"]),
        ("SELECTED_GROUP", &["author"]),
    ] {
        let post = publish(&db, author, media, visibility).await;
        let path = format!("/api/v1/posts/{post}/media/{media}");
        let missing = format!("/api/v1/posts/{post}/media/{}", Uuid::new_v4());
        for (name, viewer) in &viewers {
            let (status, body) = send(&app, "GET", &path, Some(&token(*viewer)), None).await;
            if allowed.contains(name) {
                assert_eq!(status, StatusCode::OK, "{name} {visibility}");
                let url = body["url"].as_str().unwrap();
                assert!(url.contains("X-Amz-Expires=60&"), "{url}");
                assert_eq!(fetch(url).await.0, 200);
            } else {
                // The same answer as for a picture that does not exist.
                let absent = send(&app, "GET", &missing, Some(&token(*viewer)), None).await;
                assert_eq!((status, body), absent, "{name} {visibility}");
                assert_eq!(status, StatusCode::NOT_FOUND);
            }
        }
        assert_eq!(send(&app, "GET", &path, None, None).await.0, StatusCode::UNAUTHORIZED);
    }

    let post = publish(&db, author, media, "FRIENDS").await;
    let path = format!("/api/v1/posts/{post}/media/{media}");
    for change in ["deleted_at", "removed_by_moderation_at"] {
        sqlx::query(sqlx::AssertSqlSafe(format!("UPDATE posts SET {change} = now() WHERE id = $1")))
            .bind(post)
            .execute(&db)
            .await
            .unwrap();
        for name in ["author", "friend"] {
            let (status, _) = send(&app, "GET", &path, Some(&token(id(name))), None).await;
            assert_eq!(status, StatusCode::NOT_FOUND, "{change} {name}");
        }
        sqlx::query(sqlx::AssertSqlSafe(format!("UPDATE posts SET {change} = NULL WHERE id = $1")))
            .bind(post)
            .execute(&db)
            .await
            .unwrap();
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn location_is_removed_and_the_original_is_deleted(db: PgPool) {
    let app = app(&db);
    let author = person(&db, "author").await;
    let original = picture(40, 20);
    assert!(contains(&original, b"Exif") && contains(&original, b"GPS-MARKER"));
    let (media, status, info) = upload(&app, author, original).await;
    // The quarter turn is applied to the pixels, because its instruction is removed with the rest.
    assert_eq!((status, &info["width"], &info["height"]), (StatusCode::OK, &json!(20), &json!(40)));
    assert!(store().get(&format!("uploads/{media}"), 1 << 20).await.unwrap().is_none());

    let post = publish(&db, author, media, "ONLY_ME").await;
    let path = format!("/api/v1/posts/{post}/media/{media}");
    let (_, link) = send(&app, "GET", &path, Some(&token(author)), None).await;
    let (_, stored) = fetch(link["url"].as_str().unwrap()).await;
    assert_eq!(image::guess_format(&stored).unwrap(), image::ImageFormat::Jpeg);
    assert!(!contains(&stored, b"Exif") && !contains(&stored, b"GPS-MARKER"));
}

#[sqlx::test(migrations = "./migrations")]
async fn storage_refuses_unsigned_changed_and_expired_links(_db: PgPool) {
    let store = store();
    let name = format!("media/{}", Uuid::new_v4());
    store.put(&name, "image/jpeg", vec![1, 2, 3]).await.unwrap();
    let url = store.read_url(&name, Duration::from_secs(1));
    assert_eq!(fetch(&url).await, (200, vec![1, 2, 3]));
    assert_eq!(fetch(url.split('?').next().unwrap()).await.0, 403);
    assert_eq!(fetch(&url.replace("X-Amz-Expires=1&", "X-Amz-Expires=600&")).await.0, 403);
    tokio::time::sleep(Duration::from_millis(2200)).await;
    assert_eq!(fetch(&url).await.0, 403);
}

#[sqlx::test(migrations = "./migrations")]
async fn wrong_files_are_refused(db: PgPool) {
    let app = app(&db);
    let author = person(&db, "author").await;
    let auth = token(author);

    let body = json!({ "id": Uuid::new_v4(), "contentType": "image/svg+xml", "byteSize": 10 });
    let (status, problem) = send(&app, "POST", "/api/v1/media/uploads", Some(&auth), Some(body)).await;
    assert_eq!((status, &problem["code"]), (StatusCode::UNPROCESSABLE_ENTITY, &json!("VALIDATION")));
    assert_eq!(problem["fields"][0]["field"], "contentType");
    assert_eq!(
        ask_upload(&app, author, Uuid::new_v4(), 11 * 1024 * 1024).await.0,
        StatusCode::PAYLOAD_TOO_LARGE
    );

    // The link accepts only the declared size and type.
    let (_, link) = ask_upload(&app, author, Uuid::new_v4(), 100).await;
    let url = link["url"].as_str().unwrap();
    assert_eq!(put(url, "image/jpeg", vec![0; 101]).await, 403);
    assert_eq!(put(url, "text/html", vec![0; 100]).await, 403);

    // A text file that claims to be a picture, and a picture that is cut short.
    let mut short = picture(400, 400);
    short.truncate(600);
    for bytes in [b"<script>alert(1)</script>".to_vec(), short] {
        let (id, status, _) = upload(&app, author, bytes).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert!(store().get(&format!("uploads/{id}"), 1 << 20).await.unwrap().is_none());
    }

    // Nothing was sent yet.
    let id = Uuid::new_v4();
    ask_upload(&app, author, id, 10).await;
    let complete = format!("/api/v1/media/{id}/complete");
    assert_eq!(send(&app, "POST", &complete, Some(&auth), None).await.0, StatusCode::UNPROCESSABLE_ENTITY);
}

#[sqlx::test(migrations = "./migrations")]
async fn repeating_a_step_changes_nothing(db: PgPool) {
    let app = app(&db);
    let (author, other) = (person(&db, "author").await, person(&db, "other").await);
    let (id, bytes) = (Uuid::new_v4(), picture(40, 20));
    assert_eq!(ask_upload(&app, author, id, bytes.len()).await.0, StatusCode::CREATED);
    let (status, link) = ask_upload(&app, author, id, bytes.len()).await;
    assert_eq!(status, StatusCode::CREATED);
    // Another person cannot take over the ID or finish the upload.
    assert_eq!(ask_upload(&app, other, id, bytes.len()).await.0, StatusCode::CONFLICT);
    put(link["url"].as_str().unwrap(), "image/jpeg", bytes.clone()).await;
    let complete = format!("/api/v1/media/{id}/complete");
    assert_eq!(send(&app, "POST", &complete, Some(&token(other)), None).await.0, StatusCode::NOT_FOUND);

    let auth = token(author);
    let (first, second) = tokio::join!(
        send(&app, "POST", &complete, Some(&auth), None),
        send(&app, "POST", &complete, Some(&auth), None)
    );
    assert_eq!(first.0, StatusCode::OK);
    assert_eq!(first, second);
    assert_eq!(ask_upload(&app, author, id, bytes.len()).await.0, StatusCode::CONFLICT);
    let rows: i64 = sqlx::query_scalar("SELECT count(*) FROM post_media").fetch_one(&db).await.unwrap();
    assert_eq!(rows, 1);
}

#[sqlx::test(migrations = "./migrations")]
async fn bad_tokens_are_refused(db: PgPool) {
    let app = app(&db);
    let author = person(&db, "author").await;
    let path = format!("/api/v1/posts/{}/media/{}", Uuid::new_v4(), Uuid::new_v4());
    let changed = |name: &str, value: Value| {
        let mut all = claims(author);
        all[name] = value;
        token_with(7, &all)
    };
    let good = token(author);
    let mut parts: Vec<_> = good.split('.').map(str::to_owned).collect();
    parts[1] = URL_SAFE_NO_PAD.encode(claims(Uuid::new_v4()).to_string());
    let unsigned = format!("{}.{}.", URL_SAFE_NO_PAD.encode(r#"{"alg":"none","kid":"test"}"#), parts[1]);
    let bad = [
        ("expired", changed("exp", json!(now() - NOW_OFFSET_HOUR))),
        ("wrong audience", changed("aud", json!("other"))),
        ("wrong issuer", changed("iss", json!("https://other.test"))),
        ("no person", changed("sub", Value::Null)),
        ("other key", token_with(9, &claims(author))),
        ("altered", parts.join(".")),
        ("unsigned", unsigned),
        ("nonsense", "x".into()),
    ];
    for (name, token) in bad {
        let (status, problem) = send(&app, "GET", &path, Some(&token), None).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{name}");
        assert_eq!(problem["code"], "UNAUTHENTICATED");
    }
    assert_eq!(send(&app, "GET", &path, Some(&good), None).await.0, StatusCode::NOT_FOUND);
    // A valid token for a person without a profile cannot create anything.
    assert_eq!(ask_upload(&app, Uuid::new_v4(), Uuid::new_v4(), 10).await.0, StatusCode::UNAUTHORIZED);
}

#[sqlx::test(migrations = "./migrations")]
async fn health_and_unknown_paths(db: PgPool) {
    let app = app(&db);
    assert_eq!(send(&app, "GET", "/health", None, None).await.0, StatusCode::OK);
    let (status, problem) = send(&app, "GET", "/nothing", None, None).await;
    assert_eq!((status, &problem["status"]), (StatusCode::NOT_FOUND, &json!(404)));
}

#[sqlx::test(migrations = "./migrations")]
async fn without_sign_in_and_storage_nothing_private_is_reachable(db: PgPool) {
    let author = person(&db, "author").await;
    let path = format!("/api/v1/posts/{}/media/{}", Uuid::new_v4(), Uuid::new_v4());
    let closed = router(App { db: db.clone(), store: None, verifier: Arc::new(Verifier::refuse_all()) });
    assert_eq!(send(&closed, "GET", "/health", None, None).await.0, StatusCode::OK);
    assert_eq!(send(&closed, "GET", &path, Some(&token(author)), None).await.0, StatusCode::UNAUTHORIZED);
}
