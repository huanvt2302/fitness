//! Needs the services in `compose.test.yml`. Each test gets its own empty database.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::{sync::Arc, time::Duration};

use axum::{
    Router,
    http::{Method, StatusCode},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use common::*;
use fitness_api::{App, auth::Verifier, config::StorageConfig, jobs::Worker, router, store::Store};
use image::{ExtendedColorType, ImageEncoder, codecs::jpeg::JpegEncoder};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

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
    // The group is one that nobody is in.
    sqlx::query("INSERT INTO posts (id, author_id, visibility, group_id) VALUES ($1, $2, $3, CASE WHEN $3 = 'SELECTED_GROUP' THEN gen_random_uuid() END)")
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
    let closed = router(App {
        db: db.clone(),
        store: None,
        verifier: Arc::new(Verifier::refuse_all()),
        limits: Arc::default(),
        turns: Arc::default(),
        contact: None,
        admin_site: None,
        ai: no_ai(),
    });
    assert_eq!(send(&closed, "GET", "/health", None, None).await.0, StatusCode::OK);
    assert_eq!(send(&closed, "GET", &path, Some(&token(author)), None).await.0, StatusCode::UNAUTHORIZED);
}

async fn call(app: &Router, who: Uuid, method: &str, path: &str) -> StatusCode {
    send(app, method, &format!("/api/v1{path}"), Some(&token(who)), None).await.0
}

async fn stored(key: &str) -> bool {
    store().get(key, 1 << 20).await.unwrap().is_some()
}

async fn key_of(db: &PgPool, media: Uuid) -> String {
    sqlx::query_scalar("SELECT object_key FROM post_media WHERE id = $1")
        .bind(media)
        .fetch_one(db)
        .await
        .unwrap()
}

/// Makes every waiting job due and runs them twice, as after a crash.
async fn run_jobs(db: &PgPool) {
    let worker = Worker::new(db.clone(), Some(store()), None, None);
    for _ in 0..2 {
        sqlx::query("UPDATE jobs SET run_after = now() - interval '1 second'").execute(db).await.unwrap();
        worker.tick().await;
    }
    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM jobs").fetch_one(db).await.unwrap();
    assert_eq!(left, 0);
}

#[sqlx::test(migrations = "./migrations")]
async fn an_unused_picture_can_be_deleted(db: PgPool) {
    let app = app(&db);
    let (owner, other) = (person(&db, "owner").await, person(&db, "other").await);
    let (media, status, _) = upload(&app, owner, picture(40, 20)).await;
    assert_eq!(status, StatusCode::OK);
    let (path, key) = (format!("/media/{media}"), key_of(&db, media).await);
    assert_eq!(call(&app, other, "DELETE", &path).await, StatusCode::NOT_FOUND);
    // A file that arrives late, through a link that is still valid.
    store().put(&format!("uploads/{media}"), "image/jpeg", vec![1]).await.unwrap();
    assert_eq!(call(&app, owner, "DELETE", &path).await, StatusCode::NO_CONTENT);
    assert_eq!(call(&app, owner, "DELETE", &path).await, StatusCode::NOT_FOUND);
    assert_eq!(call(&app, owner, "POST", &format!("{path}/complete")).await, StatusCode::NOT_FOUND);
    let late: bool = sqlx::query_scalar(
        "SELECT run_after > now() + interval '5 minutes' FROM jobs WHERE payload->>'key' LIKE 'uploads/%'",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    assert!(late, "the original is deleted after its upload link has ended");
    run_jobs(&db).await;
    assert!(!stored(&key).await && !stored(&format!("uploads/{media}")).await);

    // An upload that never finished.
    let waiting = Uuid::new_v4();
    ask_upload(&app, owner, waiting, 10).await;
    assert_eq!(call(&app, owner, "DELETE", &format!("/media/{waiting}")).await, StatusCode::NO_CONTENT);
    assert_eq!(call(&app, owner, "DELETE", "/media/x").await, StatusCode::BAD_REQUEST);
}

/// A post that has failed for a day asks for a new link just before its picture is cleared away.
#[sqlx::test(migrations = "./migrations")]
async fn an_upload_that_arrives_after_the_daily_clearing_is_removed(db: PgPool) {
    let app = app(&db);
    let owner = person(&db, "owner").await;
    let (id, bytes) = (Uuid::new_v4(), picture(40, 20));
    ask_upload(&app, owner, id, bytes.len()).await;
    sqlx::query("UPDATE post_media SET created_at = now() - interval '24 hours 1 minute'")
        .execute(&db)
        .await
        .unwrap();
    let (status, link) = ask_upload(&app, owner, id, bytes.len()).await;
    assert_eq!(status, StatusCode::CREATED);
    Worker::new(db.clone(), Some(store()), None, None).tick().await;
    assert_eq!(call(&app, owner, "POST", &format!("/media/{id}/complete")).await, StatusCode::NOT_FOUND);
    assert_eq!(put(link["url"].as_str().unwrap(), "image/jpeg", bytes).await, 200);
    let original = format!("uploads/{id}");
    assert!(stored(&original).await);
    run_jobs(&db).await;
    assert!(!stored(&original).await);
}

#[sqlx::test(migrations = "./migrations")]
async fn a_published_picture_is_erased_with_its_post(db: PgPool) {
    let app = app(&db);
    let author = person(&db, "author").await;
    let (media, _, info) = upload(&app, author, picture(40, 20)).await;
    let key = key_of(&db, media).await;
    // The clean-up that was planned before the file was stored finds it in use.
    run_jobs(&db).await;
    assert!(stored(&key).await);

    let post = Uuid::new_v4();
    let body = json!({ "id": post, "mediaIds": [media] });
    let (status, created) = send(&app, "POST", "/api/v1/posts", Some(&token(author)), Some(body)).await;
    assert_eq!((status, &created["media"][0]), (StatusCode::CREATED, &info));
    assert_eq!(call(&app, author, "DELETE", &format!("/media/{media}")).await, StatusCode::CONFLICT);
    let link = format!("/posts/{post}/media/{media}");
    assert_eq!(call(&app, author, "GET", &link).await, StatusCode::OK);
    assert_eq!(call(&app, author, "DELETE", &format!("/posts/{post}")).await, StatusCode::NO_CONTENT);
    assert_eq!(call(&app, author, "GET", &link).await, StatusCode::NOT_FOUND);
    run_jobs(&db).await;
    assert!(!stored(&key).await);
}

#[sqlx::test(migrations = "./migrations")]
async fn a_picture_that_was_stored_but_not_recorded_is_removed(db: PgPool) {
    let app = app(&db);
    let author = person(&db, "author").await;
    let id = Uuid::new_v4();
    let bytes = picture(40, 20);
    let (_, link) = ask_upload(&app, author, id, bytes.len()).await;
    put(link["url"].as_str().unwrap(), "image/jpeg", bytes).await;
    // The last step fails, as if the server had stopped after storing the new file.
    sqlx::query("ALTER TABLE post_media ADD CONSTRAINT broken CHECK (status <> 'READY')")
        .execute(&db)
        .await
        .unwrap();
    let status = call(&app, author, "POST", &format!("/media/{id}/complete")).await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    let key: String = sqlx::query_scalar(
        "SELECT payload->>'key' FROM jobs WHERE run_after > now() + interval '59 minutes'",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    assert!(key.starts_with("media/") && stored(&key).await);
    run_jobs(&db).await;
    assert!(!stored(&key).await);
}

#[sqlx::test(migrations = "./migrations")]
async fn people_being_deleted_and_too_many_uploads_are_refused(db: PgPool) {
    let app = app(&db);
    let author = person(&db, "author").await;
    let body = json!({ "id": Uuid::new_v4(), "contentType": "image/jpeg", "byteSize": 10 });
    for _ in 0..60 {
        let path = "/api/v1/media/uploads";
        let (status, _) = send(&app, "POST", path, Some(&token(author)), Some(body.clone())).await;
        assert_eq!(status, StatusCode::CREATED);
    }
    let (status, problem) = ask_upload(&app, author, Uuid::new_v4(), 10).await;
    assert_eq!((status, &problem["code"]), (StatusCode::TOO_MANY_REQUESTS, &json!("RATE_LIMITED")));

    let leaving = person(&db, "leaving").await;
    let (media, ..) = upload(&app, leaving, picture(40, 20)).await;
    let post = publish(&db, leaving, media, "ONLY_ME").await;
    sqlx::query("UPDATE profiles SET deletion_requested_at = now() WHERE id = $1")
        .bind(leaving)
        .execute(&db)
        .await
        .unwrap();
    for (method, path) in [
        ("GET", format!("/posts/{post}/media/{media}")),
        ("POST", format!("/media/{media}/complete")),
        ("DELETE", format!("/media/{media}")),
    ] {
        assert_eq!(call(&app, leaving, method, &path).await, StatusCode::UNAUTHORIZED, "{method} {path}");
    }
    assert_eq!(ask_upload(&app, leaving, Uuid::new_v4(), 10).await.0, StatusCode::UNAUTHORIZED);
}

fn segment(marker: u8, body: &[u8]) -> Vec<u8> {
    [&[0xff, marker], &(body.len() as u16 + 2).to_be_bytes()[..], body].concat()
}

/// The size of the picture and its three colours, in full resolution.
fn frame(marker: u8, width: u16, height: u16) -> Vec<u8> {
    let [h, w] = [height.to_be_bytes(), width.to_be_bytes()];
    segment(marker, &[8, h[0], h[1], w[0], w[1], 3, 1, 0x11, 0, 2, 0x11, 0, 3, 0x11, 0])
}

/// A grey progressive JPEG whose brightness is made more exact in `more` further scans.
fn layered(width: u16, height: u16, more: usize) -> Vec<u8> {
    let codes = [&[0x00, 1][..], &[0; 15], &[0]].concat();
    let scan = |step| segment(0xda, &[3, 1, 0, 2, 0, 3, 0, 0, 0, step]);
    // One bit for each block of 8 by 8 pixels in each colour.
    let bits = vec![0; usize::from(width).div_ceil(8) * usize::from(height).div_ceil(8) * 3 / 8 + 1];
    let mut file = vec![0xff, 0xd8];
    file.extend(segment(0xdb, &[&[0][..], &[1; 64]].concat()));
    file.extend([frame(0xc2, width, height), segment(0xc4, &codes), scan(0x01), bits.clone()].concat());
    for _ in 0..more {
        file.extend([scan(0x10), bits.clone()].concat());
    }
    file.extend([0xff, 0xd9]);
    file
}

/// The place of the only part of a picture that starts with this marker.
fn place(file: &[u8], marker: u8) -> usize {
    file.windows(2).position(|pair| pair == [0xff, marker]).unwrap()
}

async fn is_refused(app: &Router, who: Uuid, name: &str, file: Vec<u8>) {
    let (_, status, problem) = upload(app, who, file).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{name}: {problem}");
    assert_eq!(problem["fields"], json!([{ "field": "file", "reason": "notAnImage" }]), "{name}");
}

/// A small file can claim any size, and it can claim several.
#[sqlx::test(migrations = "./migrations")]
async fn a_file_that_lies_about_its_size_is_refused(db: PgPool) {
    let app = app(&db);
    let author = person(&db, "author").await;
    // Just within the limit. It is made smaller.
    let (_, status, info) = upload(&app, author, layered(3000, 2000, 1)).await;
    assert_eq!((status, &info["width"], &info["height"]), (StatusCode::OK, &json!(2048), &json!(1365)));

    let good = picture(64, 32);
    let size = place(&good, 0xc0) + 5;
    // One pixel row more than 6 megapixels, a side of more than 10,000, and the largest that a file can name.
    for (width, height) in [(3000u16, 2001u16), (10_001, 100), (65_535, 65_535)] {
        let mut file = good.clone();
        file[size..size + 4].copy_from_slice(&[height.to_be_bytes(), width.to_be_bytes()].concat());
        is_refused(&app, author, &format!("{width} x {height}"), file).await;
    }
    // The height comes after the picture instead.
    let mut late = good.clone();
    late[size..size + 2].fill(0);
    let end = late.len() - 2;
    late.splice(end..end, segment(0xdc, &9000u16.to_be_bytes()));
    is_refused(&app, author, "height at the end", late).await;
    // A second size, before and after the picture data.
    for (name, marker) in [("before", 0xda), ("after", 0xd9)] {
        for kind in [0xc0, 0xc2] {
            let mut file = good.clone();
            let at = if marker == 0xd9 { file.len() - 2 } else { place(&file, marker) };
            file.splice(at..at, frame(kind, 9990, 9990));
            is_refused(&app, author, &format!("second size {name}, {kind:x}"), file).await;
        }
    }
    // The size of a preview inside the metadata does not count.
    // The picture itself is turned a quarter.
    let mut preview = good.clone();
    preview.splice(2..2, segment(0xe1, &[&b"Exif\0\0"[..], &frame(0xc0, 9990, 9990)].concat()));
    let (_, status, info) = upload(&app, author, preview).await;
    assert_eq!((status, &info["width"], &info["height"]), (StatusCode::OK, &json!(32), &json!(64)));
}

/// The decoder goes through the whole picture for each scan. It must stop at some number of them.
#[sqlx::test(migrations = "./migrations")]
async fn a_file_with_very_many_scans_is_refused(db: PgPool) {
    let app = app(&db);
    let author = person(&db, "author").await;
    assert_eq!(upload(&app, author, layered(320, 160, 20)).await.1, StatusCode::OK);
    is_refused(&app, author, "many scans", layered(320, 160, 150)).await;
}

/// The phone always sends JPEG. A decoder that is not needed is one more way in.
#[sqlx::test(migrations = "./migrations")]
async fn only_jpeg_is_accepted(db: PgPool) {
    let app = app(&db);
    let author = person(&db, "author").await;
    let body = json!({ "id": Uuid::new_v4(), "contentType": "image/webp", "byteSize": 10 });
    let (status, problem) =
        send(&app, "POST", "/api/v1/media/uploads", Some(&token(author)), Some(body)).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(problem["fields"], json!([{ "field": "contentType", "reason": "unsupported" }]));
    // A valid lossless WebP of 64 by 32 pixels in one colour, sent as a JPEG.
    let webp = b"RIFF\x24\0\0\0WEBPVP8L\x17\0\0\0\x2f\x3f\xc0\x07\0\x07\x50\xd0\x6a\xd5\xa3\xff\x01\x20\x21\xfc\x3f\xaf\x46\xf4\x3f\xf5\x01\0";
    is_refused(&app, author, "webp", webp.to_vec()).await;
}

/// Pictures that are processed at the same time, and those that may wait for that (C6).
const TURNS: usize = 3;
const WAITING: usize = 30;
/// Those of one person, waiting or being processed.
const PER_PERSON: usize = 4;

async fn start_completing(app: &Router, who: Uuid) -> tokio::task::JoinHandle<StatusCode> {
    let id = Uuid::new_v4();
    assert_eq!(ask_upload(app, who, id, 100).await.0, StatusCode::CREATED);
    let app = app.clone();
    tokio::spawn(async move { call(&app, who, "POST", &format!("/media/{id}/complete")).await })
}

/// Each of them is from another person.
async fn start_completing_many(
    app: &Router,
    db: &PgPool,
    count: usize,
) -> Vec<tokio::task::JoinHandle<StatusCode>> {
    let mut requests = Vec::new();
    for _ in 0..count {
        let who = person(db, &format!("p{}", &Uuid::new_v4().simple().to_string()[..12])).await;
        requests.push(start_completing(app, who).await);
    }
    requests
}

/// Ten uploads and slow storage must not take the database connections of everyone else (C6).
#[sqlx::test(migrations = "./migrations")]
async fn many_pictures_at_once_do_not_stop_the_others(db: PgPool) {
    let storage = FakeStorage::start(&db, picture(40, 20)).await;
    let app = app_with(&db, storage.store());
    let reader = person(&db, "reader").await;
    let requests = start_completing_many(&app, &db, 10).await;
    while storage.downloads() < TURNS {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(storage.downloads(), TURNS, "pictures are processed at the same time");
    let feed = tokio::time::timeout(Duration::from_secs(5), call(&app, reader, "GET", "/feed")).await;
    assert_eq!(feed.expect("the feed answers meanwhile"), StatusCode::OK);
    storage.open();
    for request in requests {
        assert_eq!(request.await.unwrap(), StatusCode::OK);
    }
}

/// A finished picture that waits for slow storage still takes memory, so its turn has not ended.
#[sqlx::test(migrations = "./migrations")]
async fn a_picture_keeps_its_turn_until_it_is_stored(db: PgPool) {
    let storage = FakeStorage::start(&db, picture(40, 20)).await;
    storage.open();
    storage.hold_uploads();
    let app = app_with(&db, storage.store());
    let requests = start_completing_many(&app, &db, 10).await;
    while storage.downloads() < TURNS {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(storage.downloads(), TURNS);
    storage.open_uploads();
    for request in requests {
        assert_eq!(request.await.unwrap(), StatusCode::OK);
    }
}

/// Above a certain number of waiting pictures the phone is told to come back. It treats this as temporary.
#[sqlx::test(migrations = "./migrations")]
async fn too_many_waiting_pictures_are_sent_away(db: PgPool) {
    let storage = FakeStorage::start(&db, picture(40, 20)).await;
    let app = app_with(&db, storage.store());
    let author = person(&db, "author").await;
    let mut requests = start_completing_many(&app, &db, TURNS).await;
    while storage.downloads() < TURNS {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    requests.extend(start_completing_many(&app, &db, WAITING).await);
    tokio::time::sleep(Duration::from_millis(500)).await;
    let id = Uuid::new_v4();
    ask_upload(&app, author, id, 100).await;
    let path = format!("/api/v1/media/{id}/complete");
    let request = axum::http::Request::post(&path)
        .header("authorization", format!("Bearer {}", token(author)))
        .body(axum::body::Body::empty())
        .unwrap();
    let answer = tokio::time::timeout(Duration::from_secs(5), app.clone().oneshot(request));
    let answer = answer.await.expect("it is answered at once").unwrap();
    assert_eq!(answer.status(), StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(answer.headers()["retry-after"], "5");
    let body = axum::body::to_bytes(answer.into_body(), 1 << 20).await.unwrap();
    let problem: Value = serde_json::from_slice(&body).unwrap();
    // The phone gives up for good after CAPABILITY_UNAVAILABLE.
    assert_eq!(problem["code"], "RATE_LIMITED");
    storage.open();
    for request in requests {
        assert_eq!(request.await.unwrap(), StatusCode::OK);
    }
    assert_eq!(send(&app, "POST", &path, Some(&token(author)), None).await.0, StatusCode::OK);
}

/// One person cannot take the places of the others, neither with uploads nor with profile pictures.
#[sqlx::test(migrations = "./migrations")]
async fn one_person_takes_only_a_few_places(db: PgPool) {
    let storage = FakeStorage::start(&db, picture(40, 20)).await;
    let app = app_with(&db, storage.store());
    let (author, other) = (person(&db, "author").await, person(&db, "other").await);
    let ready = Uuid::new_v4();
    ask_upload(&app, author, ready, 100).await;
    sqlx::query("UPDATE post_media SET status = 'READY', object_key = 'media/r.jpg', width = 4, height = 2")
        .execute(&db)
        .await
        .unwrap();
    let mut requests = Vec::new();
    for _ in 0..PER_PERSON {
        requests.push(start_completing(&app, author).await);
    }
    tokio::time::sleep(Duration::from_millis(500)).await;
    let id = Uuid::new_v4();
    ask_upload(&app, author, id, 100).await;
    let complete = format!("/api/v1/media/{id}/complete");
    let avatar = json!({ "mediaId": ready });
    for (method, path, body) in
        [("POST", complete.as_str(), None), ("PUT", "/api/v1/me/avatar", Some(avatar.clone()))]
    {
        let token = token(author);
        let answer = send(&app, method, path, Some(&token), body);
        let answer = tokio::time::timeout(Duration::from_secs(5), answer).await;
        let (status, problem) = answer.expect("it is answered at once");
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{path}");
        assert_eq!(problem["code"], "RATE_LIMITED", "{path}");
    }

    // A request that the phone gave up leaves its place, and other people have their own.
    requests.pop().unwrap().abort();
    requests.push(start_completing(&app, author).await);
    requests.push(start_completing(&app, other).await);
    tokio::time::sleep(Duration::from_millis(500)).await;
    storage.open();
    for request in requests {
        assert_eq!(request.await.unwrap(), StatusCode::OK);
    }
    assert_eq!(send(&app, "POST", &complete, Some(&token(author)), None).await.0, StatusCode::OK);
    let set = send(&app, "PUT", "/api/v1/me/avatar", Some(&token(author)), Some(avatar)).await;
    assert_eq!(set.0, StatusCode::OK, "{}", set.1);
}

#[derive(Clone, Default)]
struct Log(Arc<std::sync::Mutex<Vec<u8>>>);

impl std::io::Write for Log {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// It is expected, so it is a warning, and it does not say who it was.
#[sqlx::test(migrations = "./migrations")]
async fn a_picture_that_is_sent_away_is_logged_as_a_warning(db: PgPool) {
    let log = Log::default();
    let writer = log.clone();
    let subscriber = tracing_subscriber::fmt().with_ansi(false).with_writer(move || writer.clone()).finish();
    let _guard = tracing::subscriber::set_default(subscriber);
    let storage = FakeStorage::start(&db, picture(40, 20)).await;
    let app = app_with(&db, storage.store());
    let author = person(&db, "author").await;
    let mut requests = Vec::new();
    for _ in 0..PER_PERSON {
        requests.push(start_completing(&app, author).await);
    }
    tokio::time::sleep(Duration::from_millis(500)).await;
    let id = Uuid::new_v4();
    ask_upload(&app, author, id, 100).await;
    let status = call(&app, author, "POST", &format!("/media/{id}/complete")).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    let text = String::from_utf8(log.0.lock().unwrap().clone()).unwrap();
    let warnings: Vec<_> = text.lines().filter(|line| line.contains(" WARN ")).collect();
    assert_eq!(warnings.len(), 1, "{text}");
    for private in [author, id] {
        assert!(!text.contains(&private.to_string()), "{text}");
    }
    storage.open();
    for request in requests {
        assert_eq!(request.await.unwrap(), StatusCode::OK);
    }
}

/// Another request finishes or deletes the upload while this one reads the original or stores its picture.
#[sqlx::test(migrations = "./migrations")]
async fn finishing_twice_keeps_the_first_result(db: PgPool) {
    let storage = FakeStorage::start(&db, picture(40, 20)).await;
    storage.open();
    let app = app_with(&db, storage.store());
    let author = person(&db, "author").await;
    let finished =
        "UPDATE post_media SET status = 'READY', object_key = 'media/first.jpg', width = 7, height = 9";
    let deleted = "DELETE FROM post_media";
    // The first request also deletes the original. Only a file that was stored needs a job.
    for (method, answer, files) in [(Method::GET, StatusCode::NOT_FOUND, 0), (Method::PUT, StatusCode::OK, 1)]
    {
        for sql in [finished, deleted] {
            sqlx::raw_sql("DELETE FROM jobs; DELETE FROM post_media").execute(&db).await.unwrap();
            let id = Uuid::new_v4();
            ask_upload(&app, author, id, 100).await;
            storage.on(method.clone(), sql, answer);
            let path = format!("/api/v1/media/{id}/complete");
            let (status, info) = send(&app, "POST", &path, Some(&token(author)), None).await;
            if sql == finished {
                let first = json!({ "mediaId": id, "width": 7, "height": 9 });
                assert_eq!((status, info), (StatusCode::OK, first), "{method}");
                assert_eq!(key_of(&db, id).await, "media/first.jpg");
            } else {
                assert_eq!(status, StatusCode::NOT_FOUND, "{method} {info}");
            }
            // The file that nobody uses is left to its job.
            let left: i64 = sqlx::query_scalar(
                "SELECT count(*) FROM jobs
                 WHERE payload->>'key' LIKE 'media/%' AND (payload->'onlyIfUnused')::bool",
            )
            .fetch_one(&db)
            .await
            .unwrap();
            assert_eq!(left, files);
        }
    }
}

/// The original may hold a location. Its link still works for some minutes after the picture is finished.
#[sqlx::test(migrations = "./migrations")]
async fn an_original_that_is_sent_again_is_removed(db: PgPool) {
    let app = app(&db);
    let author = person(&db, "author").await;
    for path in ["/api/v1/me/avatar", "/api/v1/posts"] {
        let (id, bytes) = (Uuid::new_v4(), picture(40, 20));
        let (_, link) = ask_upload(&app, author, id, bytes.len()).await;
        let url = link["url"].as_str().unwrap();
        assert_eq!(put(url, "image/jpeg", bytes.clone()).await, 200);
        let complete = format!("/media/{id}/complete");
        assert_eq!(call(&app, author, "POST", &complete).await, StatusCode::OK);
        assert_eq!(put(url, "image/jpeg", bytes).await, 200);
        let (method, body) = if path.ends_with("avatar") {
            ("PUT", json!({ "mediaId": id }))
        } else {
            ("POST", json!({ "id": Uuid::new_v4(), "mediaIds": [id] }))
        };
        let (status, answer) = send(&app, method, path, Some(&token(author)), Some(body)).await;
        assert!(status.is_success(), "{path} {answer}");
        let original = format!("uploads/{id}");
        assert!(stored(&original).await);
        run_jobs(&db).await;
        assert!(!stored(&original).await, "{path}");
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn a_path_that_is_not_an_id_gets_the_usual_answer(db: PgPool) {
    let app = app(&db);
    let author = person(&db, "author").await;
    let id = Uuid::new_v4();
    for (method, path) in [
        ("GET", "/users/x".to_owned()),
        ("PUT", "/blocks/x".to_owned()),
        ("DELETE", "/media/x".to_owned()),
        ("GET", "/posts/x".to_owned()),
        ("GET", format!("/posts/{id}/media/x")),
        ("GET", "/posts/x/comments".to_owned()),
        ("DELETE", "/comments/%ff".to_owned()),
    ] {
        let path = format!("/api/v1{path}");
        let (status, problem) = send(&app, method, &path, Some(&token(author)), None).await;
        let expected = json!({ "title": "Bad Request", "status": 400, "code": "VALIDATION" });
        assert_eq!((status, problem), (StatusCode::BAD_REQUEST, expected), "{method} {path}");
        assert_eq!(send(&app, method, &path, None, None).await.0, StatusCode::UNAUTHORIZED);
    }
}

/// The API talks to storage inside the server's network, where a phone cannot reach it (C5).
#[sqlx::test(migrations = "./migrations")]
async fn links_for_phones_use_the_public_address(db: PgPool) {
    let author = person(&db, "author").await;
    let with_public = |address: &str| {
        let config = StorageConfig { public_endpoint: Some(address.into()), ..storage_config() };
        app_with(&db, Store::new(&config).unwrap())
    };
    // The same storage under another name. The signature must fit that name.
    let public = storage_config().endpoint.replace("127.0.0.1", "localhost");
    let app = with_public(&public);
    let (media, status, info) = upload(&app, author, picture(40, 20)).await;
    assert_eq!(status, StatusCode::OK, "{info}");
    let post = publish(&db, author, media, "ONLY_ME").await;
    let path = format!("/api/v1/posts/{post}/media/{media}");
    let (_, link) = send(&app, "GET", &path, Some(&token(author)), None).await;
    let url = link["url"].as_str().unwrap();
    assert!(url.starts_with(&public));
    assert_eq!(fetch(url).await.0, 200);

    // The API's own calls work even when it cannot reach the public address.
    let app = with_public("https://pictures.example.test");
    let (id, bytes) = (Uuid::new_v4(), picture(40, 20));
    let (_, link) = ask_upload(&app, author, id, bytes.len()).await;
    assert!(link["url"].as_str().unwrap().starts_with("https://pictures.example.test/"));
    store().put(&format!("uploads/{id}"), "image/jpeg", bytes).await.unwrap();
    assert_eq!(call(&app, author, "POST", &format!("/media/{id}/complete")).await, StatusCode::OK);
}

/// Reads the setting as the real program does.
#[sqlx::test(migrations = "./migrations")]
async fn the_public_address_is_a_setting(db: PgPool) {
    let reported = person(&db, "reported").await;
    sqlx::query("UPDATE profiles SET avatar_object_key = 'avatars/x.jpg' WHERE id = $1")
        .bind(reported)
        .execute(&db)
        .await
        .unwrap();
    let report: Uuid = sqlx::query_scalar(
        "INSERT INTO content_reports (target_kind, target_id, reason) VALUES ('USER', $1, 'SPAM') RETURNING id",
    )
    .bind(reported)
    .fetch_one(&db)
    .await
    .unwrap();
    let mut database: url::Url = std::env::var("DATABASE_URL").unwrap().parse().unwrap();
    database.set_path(db.connect_options().get_database().unwrap());
    let storage = storage_config();
    for (public, expected) in [
        (Some("https://pictures.example.test"), Some("https://pictures.example.test/")),
        (Some(""), Some(storage.endpoint.as_str())),
        (None, Some(storage.endpoint.as_str())),
        (Some("no address"), None),
    ] {
        let mut program = std::process::Command::new(env!("CARGO_BIN_EXE_fitness-api"));
        program.args(["reports", &report.to_string(), "--link"]).env_remove("S3_PUBLIC_ENDPOINT").envs([
            ("DATABASE_URL", database.as_str()),
            ("S3_ENDPOINT", &storage.endpoint),
            ("S3_REGION", &storage.region),
            ("S3_BUCKET", &storage.bucket),
            ("S3_ACCESS_KEY", &storage.access_key),
            ("S3_SECRET_KEY", &storage.secret_key),
        ]);
        if let Some(public) = public {
            program.env("S3_PUBLIC_ENDPOINT", public);
        }
        let output = program.output().unwrap();
        assert_eq!(output.status.success(), expected.is_some(), "{public:?}");
        let text = String::from_utf8(output.stdout).unwrap();
        assert!(expected.is_none_or(|start| text.starts_with(start)), "{public:?}");
    }
}
