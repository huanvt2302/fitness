//! Needs the services in `compose.test.yml`. Each test gets its own empty database.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
    time::Duration,
};

use axum::{
    Json, Router,
    extract::{Path, State},
    http::{HeaderMap, Method, StatusCode},
    routing::delete,
};
use common::*;
use fitness_api::{
    App,
    auth::{AuthAdmin, Verifier},
    config::{AuthAdminConfig, StorageConfig},
    jobs::{Job, Worker, enqueue, reapply_deletions},
    reports,
    store::Store,
};
use image::{ExtendedColorType, ImageEncoder, codecs::jpeg::JpegEncoder};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

const OK: StatusCode = StatusCode::OK;
const NO_CONTENT: StatusCode = StatusCode::NO_CONTENT;

async fn call(app: &Router, who: Uuid, method: &str, path: &str, body: Option<Value>) -> (StatusCode, Value) {
    send(app, method, &format!("/api/v1{path}"), Some(&token(who)), body).await
}

fn new_profile(username: &str) -> Value {
    json!({ "username": username, "displayName": "Người thử", "adultConfirmed": true,
        "termsVersion": fitness_domain::social::TERMS_VERSION })
}

async fn count(db: &PgPool, sql: &'static str) -> i64 {
    sqlx::query_scalar(sql).fetch_one(db).await.unwrap()
}

async fn run(db: &PgPool, sql: &'static str) {
    sqlx::raw_sql(sql).execute(db).await.unwrap();
}

async fn ready_media(db: &PgPool, owner: Uuid) -> (Uuid, String) {
    ready_media_of(db, owner, 900, 300).await
}

/// A stored picture whose left, middle and right thirds have different colors.
async fn ready_media_of(db: &PgPool, owner: Uuid, width: u32, height: u32) -> (Uuid, String) {
    let pixels: Vec<u8> = (0..width * height)
        .flat_map(|n| match n % width * 3 / width {
            0 => [250, 0, 0],
            1 => [0, 250, 0],
            _ => [0, 0, 250],
        })
        .collect();
    let mut jpeg = Vec::new();
    JpegEncoder::new(&mut jpeg).write_image(&pixels, width, height, ExtendedColorType::Rgb8).unwrap();
    let (id, key) = (Uuid::new_v4(), format!("media/{}.jpg", Uuid::new_v4()));
    store().put(&key, "image/jpeg", jpeg).await.unwrap();
    sqlx::query(
        "INSERT INTO post_media (id, owner_id, object_key, status, content_type) VALUES ($1, $2, $3, 'READY', 'image/jpeg')",
    )
    .bind(id)
    .bind(owner)
    .bind(&key)
    .execute(db)
    .await
    .unwrap();
    (id, key)
}

async fn exists(key: &str) -> bool {
    store().get(key, 1 << 24).await.unwrap().is_some()
}

/// A post with a picture, and a comment and a reaction of `other`.
async fn post(db: &PgPool, author: Uuid, other: Uuid) -> (Uuid, String) {
    let (media, key) = ready_media(db, author).await;
    let id = Uuid::new_v4();
    for (sql, a, b) in [
        (
            "INSERT INTO posts (id, author_id, caption, visibility) VALUES ($1, $2, 'text', 'FRIENDS')",
            id,
            author,
        ),
        ("UPDATE post_media SET post_id = $1 WHERE id = $2", id, media),
        (
            "INSERT INTO comments (id, post_id, author_id, body) VALUES (gen_random_uuid(), $1, $2, 'hi')",
            id,
            other,
        ),
        ("INSERT INTO reactions (post_id, user_id, kind) VALUES ($1, $2, 'FIRE')", id, other),
        ("INSERT INTO hidden_posts (post_id, user_id) VALUES ($1, $2)", id, other),
    ] {
        sqlx::query(sql).bind(a).bind(b).execute(db).await.unwrap();
    }
    (id, key)
}

/// Stands in for the sign-in service. Answers with the given status and remembers who was deleted.
#[derive(Clone)]
struct SignInService {
    answer: Arc<Mutex<(u16, Value)>>,
    asked: Arc<Mutex<Vec<Uuid>>>,
    url: String,
}

impl SignInService {
    async fn start() -> Self {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let service = Self {
            answer: Arc::new(Mutex::new((200, json!({})))),
            asked: Arc::default(),
            url: format!("http://{}", listener.local_addr().unwrap()),
        };
        let router = Router::new().route("/admin/users/{id}", delete(erase_user)).with_state(service.clone());
        tokio::spawn(async move { axum::serve(listener, router).await });
        service
    }

    fn set(&self, status: u16, body: Value) {
        *self.answer.lock().unwrap() = (status, body);
    }

    fn asked(&self) -> Vec<Uuid> {
        self.asked.lock().unwrap().clone()
    }

    fn admin(&self) -> AuthAdmin {
        AuthAdmin::new(&AuthAdminConfig { url: format!("{}/", self.url), token: "admin-token".into() })
            .unwrap()
    }
}

async fn erase_user(
    State(service): State<SignInService>,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
) -> (StatusCode, Json<Value>) {
    assert_eq!(headers["apikey"], "admin-token");
    assert_eq!(headers["authorization"], "Bearer admin-token");
    service.asked.lock().unwrap().push(id);
    let (status, body) = service.answer.lock().unwrap().clone();
    (StatusCode::from_u16(status).unwrap(), Json(body))
}

fn worker(db: &PgPool, service: &SignInService) -> Worker {
    Worker::new(db.clone(), Some(store()), Some(service.admin()), None)
}

fn log_file() -> PathBuf {
    std::env::temp_dir().join(format!("fitness-deletions-{}", Uuid::new_v4()))
}

// Profile

#[sqlx::test(migrations = "./migrations")]
async fn a_profile_is_created_once(db: PgPool) {
    let app = app(&db);
    let (an, binh) = (Uuid::new_v4(), Uuid::new_v4());
    assert_eq!(call(&app, an, "GET", "/me", None).await.0, StatusCode::NOT_FOUND);
    let (status, profile) = call(&app, an, "POST", "/me", Some(new_profile(" An.Nguyen "))).await;
    assert_eq!(status, OK, "{profile}");
    assert_eq!(
        profile,
        json!({ "id": an, "wordsRevision": 1, "privacyRevision": 1, "username": "an.nguyen", "displayName": "Người thử", "bio": null,
            "preferredActivities": [], "avatarVersion": null, "searchable": true, "defaultVisibility": "ONLY_ME" })
    );
    // The lost answer is given again. Other values do not change the profile.
    assert_eq!(call(&app, an, "POST", "/me", Some(new_profile("an.nguyen"))).await, (OK, profile.clone()));
    let (status, problem) = call(&app, an, "POST", "/me", Some(new_profile("other"))).await;
    assert_eq!((status, problem.get("fields")), (StatusCode::CONFLICT, None));
    let (status, problem) = call(&app, binh, "POST", "/me", Some(new_profile("AN.nguyen"))).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(problem["fields"], json!([{ "field": "username", "reason": "taken" }]));
    assert_eq!(call(&app, an, "GET", "/me", None).await, (OK, profile));
    assert_eq!(send(&app, "GET", "/api/v1/me", None, None).await.0, StatusCode::UNAUTHORIZED);
}

#[sqlx::test(migrations = "./migrations")]
async fn a_profile_needs_valid_values(db: PgPool) {
    let app = app(&db);
    for (name, value, field, reason) in [
        ("username", json!("a b c"), "username", "format"),
        ("displayName", json!("  "), "displayName", "required"),
        ("displayName", json!("ạ".repeat(51)), "displayName", "tooLong"),
        ("adultConfirmed", json!(false), "adultConfirmed", "required"),
        ("termsVersion", json!("1999"), "termsVersion", "unknown"),
    ] {
        let mut body = new_profile("someone");
        body[name] = value;
        let (status, problem) = call(&app, Uuid::new_v4(), "POST", "/me", Some(body)).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{name}");
        assert_eq!(problem["fields"], json!([{ "field": field, "reason": reason }]));
    }
    let mut extra = new_profile("someone");
    extra["birthDate"] = json!("2000-01-01");
    assert_eq!(call(&app, Uuid::new_v4(), "POST", "/me", Some(extra)).await.0, StatusCode::BAD_REQUEST);
    assert_eq!(count(&db, "SELECT count(*) FROM profiles").await, 0);
}

#[sqlx::test(migrations = "./migrations")]
async fn two_people_cannot_get_the_same_name(db: PgPool) {
    for round in 0..10 {
        let app = app(&db);
        let (an, binh) = (Uuid::new_v4(), Uuid::new_v4());
        let body = || Some(new_profile(&format!("name{round}")));
        let (a, again, b) = tokio::join!(
            call(&app, an, "POST", "/me", body()),
            call(&app, an, "POST", "/me", body()),
            call(&app, binh, "POST", "/me", body())
        );
        assert_eq!(a.0, again.0);
        let mut statuses = [a.0, b.0];
        statuses.sort();
        assert_eq!(statuses, [OK, StatusCode::CONFLICT]);
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn a_profile_can_be_changed(db: PgPool) {
    let app = app(&db);
    let me = person(&db, "viewer").await;
    let body = json!({ "wordsRevision": 1, "displayName": " New ", "bio": "about", "privacyRevision": 1,
        "preferredActivities": ["GYM", "RUNNING", "GYM"], "searchable": false, "defaultVisibility": "CLOSE_FRIENDS" });
    let (status, changed) = call(&app, me, "PATCH", "/me", Some(body)).await;
    assert_eq!(status, OK);
    assert_eq!(
        changed,
        json!({ "id": me, "wordsRevision": 2, "privacyRevision": 2, "username": "viewer", "displayName": "New",
            "bio": "about", "avatarVersion": null, "preferredActivities": ["GYM", "RUNNING"], "searchable": false,
            "defaultVisibility": "CLOSE_FRIENDS" })
    );
    let (_, same) = call(&app, me, "PATCH", "/me", Some(json!({ "bio": null, "searchable": null }))).await;
    assert_eq!(same, changed);
    let clear = json!({ "wordsRevision": 2, "bio": " ", "preferredActivities": [] });
    let (_, cleared) = call(&app, me, "PATCH", "/me", Some(clear)).await;
    assert_eq!((&cleared["bio"], &cleared["preferredActivities"]), (&Value::Null, &json!([])));
    for (body, status) in [
        (json!({ "wordsRevision": 3, "displayName": "" }), StatusCode::UNPROCESSABLE_ENTITY),
        (
            json!({ "wordsRevision": 3, "bio": "a".repeat(301), "searchable": false }),
            StatusCode::UNPROCESSABLE_ENTITY,
        ),
        (json!({ "defaultVisibility": "EVERYONE" }), StatusCode::BAD_REQUEST),
        (json!({ "username": "other" }), StatusCode::BAD_REQUEST),
    ] {
        assert_eq!(call(&app, me, "PATCH", "/me", Some(body)).await.0, status);
    }
    assert_eq!(call(&app, me, "GET", "/me", None).await.1, cleared);
}

#[sqlx::test(migrations = "./migrations")]
async fn a_picture_becomes_a_square_and_the_old_one_goes(db: PgPool) {
    let app = app(&db);
    let (me, other) = (person(&db, "viewer").await, person(&db, "other").await);
    let service = SignInService::start().await;
    let set =
        async |media: Uuid| call(&app, me, "PUT", "/me/avatar", Some(json!({ "mediaId": media }))).await;
    let current = async || -> Option<String> {
        sqlx::query_scalar("SELECT avatar_object_key FROM profiles WHERE id = $1")
            .bind(me)
            .fetch_one(&db)
            .await
            .unwrap()
    };

    // Missing, another person's, unfinished and used pictures get the same answer.
    let (foreign, _) = ready_media(&db, other).await;
    let (_, used_key) = post(&db, me, other).await;
    let used: Uuid = sqlx::query_scalar("SELECT id FROM post_media WHERE object_key = $1")
        .bind(&used_key)
        .fetch_one(&db)
        .await
        .unwrap();
    let (waiting, _) = ready_media(&db, me).await;
    sqlx::query("UPDATE post_media SET status = 'AWAITING_UPLOAD' WHERE id = $1")
        .bind(waiting)
        .execute(&db)
        .await
        .unwrap();
    for media in [Uuid::new_v4(), foreign, used, waiting] {
        let (status, problem) = set(media).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(problem["fields"], json!([{ "field": "mediaId", "reason": "notReady" }]));
    }

    let (first, first_media) = ready_media(&db, me).await;
    let (a, b) = tokio::join!(set(first), set(first));
    assert_eq!((a.0, b.0), (OK, OK));
    assert_eq!(a.1["avatarVersion"], json!(first));
    assert_eq!(set(first).await, a);
    let first_key = current().await.unwrap();
    let link = call(&app, other, "GET", &format!("/users/{me}/avatar"), None).await.1;
    let bytes = reqwest::get(link["url"].as_str().unwrap()).await.unwrap().bytes().await.unwrap();
    let picture = image::load_from_memory(&bytes).unwrap().into_rgb8();
    assert_eq!(picture.dimensions(), (512, 512));
    // The middle third is the green one.
    for x in [4, 256, 507] {
        assert!(picture.get_pixel(x, 256).0[1] > 200, "{x}");
    }

    let (second, _) = ready_media(&db, me).await;
    assert_eq!(set(second).await.1["avatarVersion"], json!(second));
    let second_key = current().await.unwrap();
    worker(&db, &service).tick().await;
    assert!(!exists(&first_key).await && !exists(&first_media).await && exists(&second_key).await);

    for _ in 0..2 {
        let (status, profile) = call(&app, me, "DELETE", "/me/avatar", None).await;
        assert_eq!((status, &profile["avatarVersion"]), (OK, &Value::Null));
    }
    // Also the file of the request that came second and was not used.
    run(&db, "UPDATE jobs SET run_after = now()").await;
    worker(&db, &service).tick().await;
    assert!(!exists(&second_key).await);
    assert_eq!(count(&db, "SELECT count(*) FROM jobs").await, 0);
    assert!(exists(&used_key).await);
}

/// The server must not build a picture of a million pixels in width from a line of 2048.
#[sqlx::test(migrations = "./migrations")]
async fn a_very_narrow_picture_costs_little(db: PgPool) {
    let app = app(&db);
    let me = person(&db, "viewer").await;
    for (width, height) in [(2048, 1), (1, 2048)] {
        let (media, _) = ready_media_of(&db, me, width, height).await;
        let request = call(&app, me, "PUT", "/me/avatar", Some(json!({ "mediaId": media })));
        let answer = tokio::time::timeout(Duration::from_secs(20), request).await;
        assert_eq!(answer.expect("it is done at once").0, OK, "{width} x {height}");
        let link = call(&app, me, "GET", &format!("/users/{me}/avatar"), None).await.1;
        let bytes = reqwest::get(link["url"].as_str().unwrap()).await.unwrap().bytes().await.unwrap();
        assert_eq!(image::load_from_memory(&bytes).unwrap().into_rgb8().dimensions(), (512, 512));
    }
}

// Deleting

/// Afterwards the sign-in user may be erased (C4).
async fn an_hour_later(db: &PgPool) {
    run(
        db,
        "UPDATE jobs SET created_at = created_at - interval '1 hour', run_after = now()
         WHERE kind = 'ERASE_ACCOUNT'",
    )
    .await;
}

fn old_token(user: Uuid, age: i64) -> String {
    let mut claims = claims(user);
    claims["amr"] = json!([{ "method": "oauth", "timestamp": now() - age }]);
    token_with(7, &claims)
}

#[sqlx::test(migrations = "./migrations")]
async fn deleting_needs_a_recent_sign_in(db: PgPool) {
    let app = app(&db);
    let me = person(&db, "viewer").await;
    let mut without = claims(me);
    without.as_object_mut().unwrap().remove("amr");
    let mut password = claims(me);
    password["amr"][0]["method"] = json!("password");
    for token in [old_token(me, 310), old_token(me, -60), token_with(7, &without), token_with(7, &password)] {
        for (method, path) in [("DELETE", "/api/v1/me/content"), ("POST", "/api/v1/me/deletion")] {
            let (status, problem) = send(&app, method, path, Some(&token), None).await;
            assert_eq!(
                (status, &problem["code"]),
                (StatusCode::FORBIDDEN, &json!("UNAUTHENTICATED")),
                "{path}"
            );
        }
        // The same token is good enough for everything else.
        assert_eq!(send(&app, "GET", "/api/v1/me", Some(&token), None).await.0, OK);
    }
    assert_eq!(count(&db, "SELECT count(*) FROM jobs").await, 0);
    let recent = old_token(me, 290);
    assert_eq!(send(&app, "DELETE", "/api/v1/me/content", Some(&recent), None).await.0, NO_CONTENT);
    let (status, _) = send(&app, "DELETE", "/api/v1/me/content", Some(&token(Uuid::new_v4())), None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test(migrations = "./migrations")]
async fn content_goes_and_the_account_stays(db: PgPool) {
    let app = app(&db);
    let (me, friend) = (person(&db, "viewer").await, person(&db, "friend").await);
    relate(&db, me, friend, "ACCEPTED").await;
    let (mine, my_key) = post(&db, me, friend).await;
    let (theirs, their_key) = post(&db, friend, me).await;
    for _ in 0..2 {
        assert_eq!(call(&app, me, "DELETE", "/me/content", None).await.0, NO_CONTENT);
    }
    let visible: bool = sqlx::query_scalar("SELECT can_view_post($1, $2) OR can_view_post($3, $2)")
        .bind(me)
        .bind(mine)
        .bind(friend)
        .fetch_one(&db)
        .await
        .unwrap();
    assert!(!visible);
    // What the person wrote on other posts is gone at once.
    let left = "SELECT (SELECT count(*) FROM comments) + (SELECT count(*) FROM reactions)";
    assert_eq!(count(&db, left).await, 2);

    let service = SignInService::start().await;
    worker(&db, &service).tick().await;
    assert_eq!(count(&db, left).await, 0);
    assert!(!exists(&my_key).await && exists(&their_key).await);
    let rows: Vec<(Uuid, Option<String>)> =
        sqlx::query_as("SELECT id, caption FROM posts ORDER BY caption NULLS FIRST")
            .fetch_all(&db)
            .await
            .unwrap();
    assert_eq!(rows, [(mine, None), (theirs, Some("text".into()))]);
    assert_eq!(count(&db, "SELECT count(*) FROM jobs").await, 0);
    assert_eq!(count(&db, "SELECT count(*) FROM friendships").await, 1);
    assert!(service.asked().is_empty());
}

#[sqlx::test(migrations = "./migrations")]
async fn an_account_disappears_at_once_and_is_erased_in_order(db: PgPool) {
    let app = app(&db);
    let (me, friend) = (person(&db, "leaving").await, person(&db, "friend").await);
    relate(&db, me, friend, "ACCEPTED").await;
    let (mine, my_key) = post(&db, me, friend).await;
    post(&db, friend, me).await;
    let (avatar, _) = ready_media(&db, me).await;
    call(&app, me, "PUT", "/me/avatar", Some(json!({ "mediaId": avatar }))).await;
    let avatar_key: String = sqlx::query_scalar("SELECT avatar_object_key FROM profiles WHERE id = $1")
        .bind(me)
        .fetch_one(&db)
        .await
        .unwrap();
    for (reporter, target) in [(me, friend), (friend, me)] {
        sqlx::query("INSERT INTO content_reports (reporter_id, target_kind, target_id, reason, details) VALUES ($1, 'USER', $2, 'SPAM', 'text')")
            .bind(reporter)
            .bind(target)
            .execute(&db)
            .await
            .unwrap();
    }

    let requests = (0..10).map(|_| {
        let (app, token) = (app.clone(), token(me));
        tokio::spawn(async move { send(&app, "POST", "/api/v1/me/deletion", Some(&token), None).await.0 })
    });
    for request in requests.collect::<Vec<_>>() {
        assert_eq!(request.await.unwrap(), NO_CONTENT);
    }
    assert_eq!(count(&db, "SELECT count(*) FROM jobs WHERE kind = 'ERASE_ACCOUNT'").await, 1);
    // A repeat works with an old sign-in too, because it changes nothing.
    let repeat = send(&app, "POST", "/api/v1/me/deletion", Some(&old_token(me, 3000)), None).await;
    assert_eq!(repeat.0, NO_CONTENT);
    let deleting = json!([{ "field": "account", "reason": "deleting" }]);
    for (method, body) in [("GET", None), ("POST", Some(new_profile("leaving")))] {
        let (status, problem) = call(&app, me, method, "/me", body).await;
        assert_eq!((status, &problem["fields"]), (StatusCode::CONFLICT, &deleting));
    }
    assert_eq!(call(&app, me, "GET", "/people?filter=FRIENDS", None).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(call(&app, friend, "GET", &format!("/users/{me}"), None).await.0, StatusCode::NOT_FOUND);
    assert_eq!(call(&app, friend, "GET", "/people?filter=FRIENDS", None).await.1["items"], json!([]));
    assert_eq!(call(&app, friend, "GET", "/users?query=leaving", None).await.1, json!([]));
    let visible: bool = sqlx::query_scalar("SELECT can_view_post($1, $2)")
        .bind(friend)
        .bind(mine)
        .fetch_one(&db)
        .await
        .unwrap();
    assert!(!visible);

    // Files and texts go at once. The sign-in user stays for an hour, so that a phone that did not hear the
    // answer can still ask and learn about it.
    let service = SignInService::start().await;
    let worker = worker(&db, &service);
    worker.tick().await;
    assert!(!exists(&my_key).await && !exists(&avatar_key).await);
    assert_eq!(count(&db, "SELECT count(*) FROM posts").await, 1);
    let waits = "SELECT count(*) FROM jobs WHERE kind = 'ERASE_ACCOUNT' AND attempts = 0
        AND run_after BETWEEN created_at + interval '1 hour' AND created_at + interval '1 hour 30 seconds'";
    assert_eq!(count(&db, waits).await, 1);
    // The hour is never cut short, not even by part of a second.
    run(&db, "UPDATE jobs SET run_after = now(), created_at = now() - interval '0.6 seconds'").await;
    worker.tick().await;
    assert!(service.asked().is_empty());
    assert_eq!(count(&db, waits).await, 1);
    let (status, problem) = call(&app, me, "GET", "/me", None).await;
    assert_eq!((status, &problem["fields"]), (StatusCode::CONFLICT, &deleting));

    // Then the sign-in service fails. The profile stays, and it is tried again.
    an_hour_later(&db).await;
    let account = "SELECT attempts::bigint FROM jobs WHERE kind = 'ERASE_ACCOUNT'";
    for (n, (status, body)) in
        [(500, json!({})), (401, json!({})), (404, json!({ "message": "no such page" }))]
            .into_iter()
            .enumerate()
    {
        service.set(status, body);
        worker.tick().await;
        assert_eq!(count(&db, account).await, n as i64 + 1);
        assert_eq!(service.asked().len(), n + 1);
        assert_eq!(count(&db, "SELECT count(*) FROM jobs WHERE run_after > now() + interval '50 seconds' AND kind = 'ERASE_ACCOUNT'").await, 1);
        run(&db, "UPDATE jobs SET run_after = now() WHERE kind = 'ERASE_ACCOUNT'").await;
    }
    assert_eq!(count(&db, "SELECT count(*) FROM profiles").await, 2);

    // The user is gone. The profile stays a day, so that an old token cannot create it again.
    service.set(404, json!({ "code": 404, "error_code": "user_not_found" }));
    worker.tick().await;
    assert_eq!(count(&db, "SELECT count(*) FROM jobs WHERE run_after BETWEEN now() + interval '23 hours 59 minutes' AND now() + interval '24 hours'").await, 1);
    assert_eq!(call(&app, me, "POST", "/me", Some(new_profile("again"))).await.0, StatusCode::CONFLICT);
    let kept: String = sqlx::query_scalar("SELECT concat(display_name, bio) FROM profiles WHERE id = $1")
        .bind(me)
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(kept, "-");

    // An upload that finished late is removed as well.
    let (_, late) = ready_media(&db, me).await;
    run(&db, "UPDATE jobs SET run_after = now()").await;
    worker.tick().await;
    assert!(!exists(&late).await);
    assert_eq!(service.asked().len(), 4);
    for (table, left) in [
        ("SELECT count(*) FROM profiles", 1),
        ("SELECT count(*) FROM posts", 1),
        ("SELECT count(*) FROM post_media", 1),
        ("SELECT (SELECT count(*) FROM comments) + (SELECT count(*) FROM reactions)", 0),
        ("SELECT count(*) FROM friendships", 0),
        ("SELECT count(*) FROM jobs", 0),
        ("SELECT count(*) FROM content_reports WHERE reporter_id IS NULL AND details IS NULL", 1),
        ("SELECT count(*) FROM content_reports WHERE details = 'text'", 1),
    ] {
        assert_eq!(count(&db, table).await, left, "{table}");
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn an_account_without_a_profile_can_be_deleted(db: PgPool) {
    let app = app(&db);
    let me = Uuid::new_v4();
    assert_eq!(
        send(&app, "POST", "/api/v1/me/deletion", Some(&old_token(me, 3000)), None).await.0,
        StatusCode::FORBIDDEN
    );
    for _ in 0..2 {
        assert_eq!(call(&app, me, "POST", "/me/deletion", None).await.0, NO_CONTENT);
    }
    assert_eq!(call(&app, me, "GET", "/me", None).await.0, StatusCode::CONFLICT);
    let service = SignInService::start().await;
    worker(&db, &service).tick().await;
    assert!(service.asked().is_empty());
    an_hour_later(&db).await;
    worker(&db, &service).tick().await;
    assert_eq!(service.asked(), [me]);
    // The token still works for an hour, but it cannot create a profile.
    assert_eq!(call(&app, me, "POST", "/me", Some(new_profile("again"))).await.0, StatusCode::CONFLICT);
    run(&db, "UPDATE jobs SET run_after = now()").await;
    worker(&db, &service).tick().await;
    assert_eq!((count(&db, "SELECT count(*) FROM jobs").await, service.asked().len()), (0, 1));
}

#[sqlx::test(migrations = "./migrations")]
async fn creating_and_deleting_at_once_leaves_no_active_profile(db: PgPool) {
    for round in 0..10 {
        let app = app(&db);
        let me = Uuid::new_v4();
        let body = Some(new_profile(&format!("name{round}")));
        let (_, deleted) =
            tokio::join!(call(&app, me, "POST", "/me", body), call(&app, me, "POST", "/me/deletion", None));
        assert_eq!(deleted.0, NO_CONTENT);
    }
    assert_eq!(count(&db, "SELECT count(*) FROM profiles WHERE deletion_requested_at IS NULL").await, 0);
    assert_eq!(count(&db, "SELECT count(*) FROM jobs").await, 10);
}

#[sqlx::test(migrations = "./migrations")]
async fn jobs_wait_for_missing_settings_and_failing_storage(db: PgPool) {
    let app = app(&db);
    let (me, other) = (person(&db, "leaving").await, person(&db, "other").await);
    let (_, key) = post(&db, me, other).await;
    call(&app, me, "POST", "/me/deletion", None).await;
    let service = SignInService::start().await;
    let state = async || -> (i16, bool, Option<String>) {
        sqlx::query_as("SELECT attempts, run_after > now(), last_error FROM jobs")
            .fetch_one(&db)
            .await
            .unwrap()
    };
    let due = async || run(&db, "UPDATE jobs SET run_after = now()").await;

    // Without storage nothing else happens, because the order must hold.
    Worker::new(db.clone(), None, Some(service.admin()), None).tick().await;
    assert_eq!(state().await, (0, true, None));
    due().await;
    let broken = Store::new(&StorageConfig {
        endpoint: "http://127.0.0.1:1".into(),
        secret_key: "secret-value".into(),
        ..storage_config()
    })
    .unwrap();
    Worker::new(db.clone(), Some(broken), Some(service.admin()), None).tick().await;
    let (attempts, later, error) = state().await;
    let error = error.unwrap();
    assert!((attempts, later) == (1, true) && !error.contains("http") && !error.contains(&key), "{error}");
    due().await;
    assert!(service.asked().is_empty() && exists(&key).await);

    // Without the admin settings, files go and the rest waits.
    an_hour_later(&db).await;
    Worker::new(db.clone(), Some(store()), None, None).tick().await;
    assert_eq!(state().await, (1, true, None));
    assert!(!exists(&key).await);
    assert_eq!(count(&db, "SELECT count(*) FROM profiles").await, 2);
    // It never gives up.
    run(&db, "UPDATE jobs SET run_after = now(), attempts = 500").await;
    service.set(503, json!({}));
    worker(&db, &service).tick().await;
    assert_eq!(state().await.0, 501);
    due().await;
    service.set(200, json!({}));
    worker(&db, &service).tick().await;
    assert_eq!(service.asked(), [me, me]);
}

#[sqlx::test(migrations = "./migrations")]
async fn a_file_in_use_is_kept_and_a_strange_job_harms_nothing(db: PgPool) {
    let me = person(&db, "viewer").await;
    let (_, used) = ready_media(&db, me).await;
    let unused = format!("media/{}.jpg", Uuid::new_v4());
    store().put(&unused, "image/jpeg", vec![1]).await.unwrap();
    run(
        &db,
        "INSERT INTO jobs (kind, payload) VALUES ('OTHER', '{\"logged\": true}'), ('DELETE_OBJECT', '{}')",
    )
    .await;
    let mut conn = db.acquire().await.unwrap();
    for key in [&used, &unused] {
        let job = Job::DeleteObject { key: key.clone(), only_if_unused: true };
        enqueue(&mut conn, &job, Duration::ZERO).await.unwrap();
    }
    let later = Job::DeleteObject { key: used.clone(), only_if_unused: false };
    enqueue(&mut conn, &later, Duration::from_secs(3600)).await.unwrap();
    drop(conn);
    let service = SignInService::start().await;
    let (one, two) = (worker(&db, &service), worker(&db, &service));
    tokio::join!(one.tick(), two.tick());
    assert!(exists(&used).await && !exists(&unused).await);
    assert_eq!(count(&db, "SELECT count(*) FROM jobs WHERE attempts = 1").await, 2);
    assert_eq!(count(&db, "SELECT count(*) FROM jobs").await, 3);
}

#[sqlx::test(migrations = "./migrations")]
async fn a_visible_post_is_never_erased(db: PgPool) {
    let (me, other) = (person(&db, "viewer").await, person(&db, "other").await);
    let (id, key) = post(&db, me, other).await;
    enqueue(&mut db.acquire().await.unwrap(), &Job::ErasePost(id), Duration::ZERO).await.unwrap();
    let service = SignInService::start().await;
    worker(&db, &service).tick().await;
    assert!(exists(&key).await);
    assert_eq!(count(&db, "SELECT count(*) FROM posts WHERE caption = 'text'").await, 1);
}

#[sqlx::test(migrations = "./migrations")]
async fn old_rows_are_removed_at_their_time(db: PgPool) {
    let (me, other) = (person(&db, "viewer").await, person(&db, "other").await);
    let service = SignInService::start().await;
    // Each pair is just before and just after its limit.
    let (_, fresh) = ready_media(&db, me).await;
    let (_, unused) = ready_media(&db, me).await;
    let (waiting, removed_key) = post(&db, me, other).await;
    let (_, recent_key) = post(&db, me, other).await;
    sqlx::query("UPDATE post_media SET created_at = now() - CASE WHEN object_key = $1 THEN interval '23 hours 59 minutes' ELSE interval '24 hours 1 minute' END WHERE post_id IS NULL")
        .bind(&fresh)
        .execute(&db)
        .await
        .unwrap();
    sqlx::query("UPDATE posts SET removed_by_moderation_at = now() - CASE WHEN id = $1 THEN interval '14 days 1 minute' ELSE interval '13 days 23 hours' END")
        .bind(waiting)
        .execute(&db)
        .await
        .unwrap();
    for (n, status, age) in [
        (0, "PENDING", "29 days 23 hours"),
        (1, "PENDING", "30 days 1 hour"),
        (2, "DECLINED", "29 days 23 hours"),
        (3, "DECLINED", "30 days 1 hour"),
        (4, "ACCEPTED", "90 days"),
    ] {
        let sender = person(&db, &format!("sender{n}")).await;
        relate(&db, sender, me, status).await;
        sqlx::query("UPDATE friendships SET created_at = now() - $2::text::interval WHERE requested_by = $1")
            .bind(sender)
            .bind(age)
            .execute(&db)
            .await
            .unwrap();
        for (n, age, state) in [
            (n * 3, "364 days", "DISMISSED"),
            (n * 3 + 1, "367 days", "ACTIONED"),
            (n * 3 + 2, "900 days", "OPEN"),
        ] {
            sqlx::query("INSERT INTO content_reports (reporter_id, target_kind, target_id, reason, status, resolved_at) VALUES ($1, 'POST', $2, 'SPAM', $3, now() - $4::text::interval)")
                .bind(sender)
                .bind(Uuid::from_u128(n))
                .bind(state)
                .bind(age)
                .execute(&db)
                .await
                .unwrap();
        }
    }
    for (hash, left) in [(b"a", "1 minute"), (b"b", "-1 minute")] {
        sqlx::query("INSERT INTO friend_invites (code_hash, creator_id, expires_at) VALUES ($1, $2, now() + $3::text::interval)")
            .bind(&hash[..])
            .bind(me)
            .bind(left)
            .execute(&db)
            .await
            .unwrap();
    }
    worker(&db, &service).tick().await;
    // Erasing the removed post was found in this round, and logged and done in the next one.
    worker(&db, &service).tick().await;
    assert!(exists(&fresh).await && !exists(&unused).await);
    assert!(exists(&recent_key).await && !exists(&removed_key).await);
    for (sql, left) in [
        ("SELECT count(*) FROM friendships", 3),
        ("SELECT count(*) FROM friend_invites", 1),
        ("SELECT count(*) FROM content_reports", 10),
        ("SELECT count(*) FROM posts", 2),
        // An upload link for the unused picture could still work, so its original is deleted once more later.
        ("SELECT count(*) FROM jobs", 1),
        (
            "SELECT count(*) FROM jobs WHERE payload->>'key' LIKE 'uploads/%' AND run_after > now() + interval '5 minutes'",
            1,
        ),
    ] {
        assert_eq!(count(&db, sql).await, left, "{sql}");
    }
    run(&db, "UPDATE posts SET deleted_at = now() - interval '29 days 23 hours' WHERE caption IS NULL").await;
    worker(&db, &service).tick().await;
    assert_eq!(count(&db, "SELECT count(*) FROM posts").await, 2);
    run(&db, "UPDATE posts SET deleted_at = now() - interval '30 days 1 hour' WHERE caption IS NULL").await;
    worker(&db, &service).tick().await;
    assert_eq!(count(&db, "SELECT count(*) FROM posts").await, 1);
}

#[sqlx::test(migrations = "./migrations")]
async fn deletions_are_logged_and_can_be_repeated(db: PgPool) {
    let app = app(&db);
    let (me, writer, other) =
        (person(&db, "leaving").await, person(&db, "writer").await, person(&db, "other").await);
    let (single, single_key) = post(&db, other, me).await;
    let (old, _) = post(&db, writer, other).await;
    call(&app, me, "POST", "/me/deletion", None).await;
    call(&app, writer, "DELETE", "/me/content", None).await;
    sqlx::query("UPDATE posts SET deleted_at = now() WHERE id = $1").bind(single).execute(&db).await.unwrap();
    enqueue(&mut db.acquire().await.unwrap(), &Job::ErasePost(single), Duration::ZERO).await.unwrap();

    // Nothing is erased while the file cannot be written.
    let service = SignInService::start().await;
    let missing = log_file().join("missing/file");
    Worker::new(db.clone(), Some(store()), Some(service.admin()), Some(missing)).tick().await;
    assert!(service.asked().is_empty() && exists(&single_key).await);
    let path = log_file();
    std::fs::write(&path, "cut short").unwrap();
    // A second round, because each deletion is written once.
    for _ in 0..2 {
        Worker::new(db.clone(), Some(store()), Some(service.admin()), Some(path.clone())).tick().await;
    }
    let text = std::fs::read_to_string(&path).unwrap();
    let mut lines: Vec<&str> = text.lines().skip(1).map(|line| line.split_once(' ').unwrap().1).collect();
    lines.sort_unstable();
    assert_eq!(lines, [format!("ACCOUNT {me}"), format!("CONTENT {writer}"), format!("POST {single}")]);
    assert!(text.starts_with("cut short\n"));
    an_hour_later(&db).await;
    worker(&db, &service).tick().await;
    assert_eq!(service.asked(), [me]);

    // The backup brings everything back. `newer` was written after the content was deleted.
    run(&db, "DELETE FROM jobs; UPDATE profiles SET deletion_requested_at = NULL; UPDATE posts SET deleted_at = NULL, created_at = created_at - interval '1 minute'").await;
    let (newer, _) = post(&db, writer, other).await;
    for _ in 0..2 {
        assert_eq!(reapply_deletions(&db, &path).await.unwrap(), (3, 1));
    }
    assert_eq!(count(&db, "SELECT count(*) FROM jobs WHERE kind = 'ERASE_ACCOUNT'").await, 1);
    let deleting: Vec<Uuid> =
        sqlx::query_scalar("SELECT id FROM profiles WHERE deletion_requested_at IS NOT NULL")
            .fetch_all(&db)
            .await
            .unwrap();
    assert_eq!(deleting, [me]);
    for (id, deleted) in [(single, true), (old, true), (newer, false)] {
        let is: bool = sqlx::query_scalar("SELECT deleted_at IS NOT NULL FROM posts WHERE id = $1")
            .bind(id)
            .fetch_one(&db)
            .await
            .unwrap();
        assert_eq!(is, deleted);
    }
    // Repeating them does not log them with a new time.
    Worker::new(db.clone(), Some(store()), Some(service.admin()), Some(path.clone())).tick().await;
    assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
    an_hour_later(&db).await;
    worker(&db, &service).tick().await;
    assert_eq!(service.asked(), [me, me]);
    std::fs::remove_file(path).unwrap();
}

/// A backup brings back comments that their writer, the post's author or the operator removed.
#[sqlx::test(migrations = "./migrations")]
async fn removed_comments_stay_removed_after_a_restore(db: PgPool) {
    let app = app(&db);
    let (author, writer) = (person(&db, "author").await, person(&db, "writer").await);
    relate(&db, author, writer, "ACCEPTED").await;
    let mut comments = Vec::new();
    for _ in 0..4 {
        let (post, _) = post(&db, author, writer).await;
        let id: Uuid = sqlx::query_scalar("SELECT id FROM comments WHERE post_id = $1")
            .bind(post)
            .fetch_one(&db)
            .await
            .unwrap();
        comments.push(id);
    }
    run(&db, "CREATE TABLE backup AS SELECT * FROM comments").await;
    for (who, comment) in [(writer, comments[0]), (author, comments[1])] {
        assert_eq!(call(&app, who, "DELETE", &format!("/comments/{comment}"), None).await.0, NO_CONTENT);
    }
    let report: Uuid = sqlx::query_scalar(
        "INSERT INTO content_reports (target_kind, target_id, reason) VALUES ('COMMENT', $1, 'PRIVACY') RETURNING id",
    )
    .bind(comments[2])
    .fetch_one(&db)
    .await
    .unwrap();
    let operator = App {
        db: db.clone(),
        store: None,
        verifier: Arc::new(Verifier::refuse_all()),
        limits: Arc::default(),
        turns: Arc::default(),
        contact: None,
        admin_site: None,
        ai: no_ai(),
    };
    reports::run(&operator, &["resolve".into(), report.to_string(), "remove".into()]).await.unwrap();
    let path = log_file();
    Worker::new(db.clone(), Some(store()), None, Some(path.clone())).tick().await;
    assert_eq!(count(&db, "SELECT count(*) FROM jobs").await, 0);
    let text = std::fs::read_to_string(&path).unwrap();
    let lines: Vec<&str> = text.lines().map(|line| line.split_once(' ').unwrap().1).collect();
    assert_eq!(lines, comments[..3].iter().map(|id| format!("COMMENT {id}")).collect::<Vec<_>>());

    run(&db, "DELETE FROM comments; INSERT INTO comments SELECT * FROM backup").await;
    for _ in 0..2 {
        assert_eq!(reapply_deletions(&db, &path).await.unwrap(), (3, 0));
        let left: Vec<Uuid> = sqlx::query_scalar("SELECT id FROM comments").fetch_all(&db).await.unwrap();
        assert_eq!(left, comments[3..]);
    }
    std::fs::remove_file(path).unwrap();
}

/// Erasure goes on without a deletion log, but nothing claims to be in one.
#[sqlx::test(migrations = "./migrations")]
async fn a_missing_deletion_log_is_not_hidden(db: PgPool) {
    let app = app(&db);
    let me = person(&db, "leaving").await;
    let (_, key) = post(&db, me, me).await;
    assert_eq!(call(&app, me, "POST", "/me/deletion", None).await.0, NO_CONTENT);
    Worker::new(db.clone(), Some(store()), None, None).tick().await;
    assert!(!exists(&key).await);
    assert_eq!(count(&db, "SELECT count(*) FROM jobs WHERE payload ? 'logged'").await, 0);
    // A log that is set later still gets what is not finished.
    let path = log_file();
    Worker::new(db.clone(), Some(store()), None, Some(path.clone())).tick().await;
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.ends_with(&format!(" ACCOUNT {me}\n")), "{text}");

    // The program says so when it starts. The wrong address stops it after that.
    let mut database: url::Url = std::env::var("DATABASE_URL").unwrap().parse().unwrap();
    database.set_path(db.connect_options().get_database().unwrap());
    for (log, warned) in [(None, true), (Some(&path), false)] {
        let mut program = std::process::Command::new(env!("CARGO_BIN_EXE_fitness-api"));
        program.env_clear().env("DATABASE_URL", database.as_str()).env("BIND", "nowhere");
        if let Some(log) = log {
            program.env("DELETION_LOG", log);
        }
        let output = program.output().unwrap();
        assert!(!output.status.success());
        let text = String::from_utf8(output.stdout).unwrap();
        let warning = text.lines().any(|line| line.contains("WARN") && line.contains("DELETION_LOG"));
        assert_eq!(warning, warned, "{text}");
    }
    std::fs::remove_file(path).unwrap();
}

/// The upload link is still valid when the account's files are erased.
#[sqlx::test(migrations = "./migrations")]
async fn an_upload_that_arrives_after_the_erasure_is_removed(db: PgPool) {
    let app = app(&db);
    let me = person(&db, "leaving").await;
    let media = Uuid::new_v4();
    let body = json!({ "id": media, "contentType": "image/jpeg", "byteSize": 3 });
    let (_, link) = call(&app, me, "POST", "/media/uploads", Some(body)).await;
    assert_eq!(call(&app, me, "POST", "/me/deletion", None).await.0, NO_CONTENT);
    let service = SignInService::start().await;
    worker(&db, &service).tick().await;
    let request = reqwest::Client::new().put(link["url"].as_str().unwrap());
    let sent = request.header("content-type", "image/jpeg").body(vec![1, 2, 3]).send().await.unwrap();
    assert_eq!(sent.status(), 200);
    run(&db, "UPDATE jobs SET run_after = now()").await;
    worker(&db, &service).tick().await;
    assert!(!exists(&format!("uploads/{media}")).await);
}

async fn delete_files(db: &PgPool, count: usize) {
    let mut conn = db.acquire().await.unwrap();
    for _ in 0..count {
        let job = Job::DeleteObject { key: format!("media/{}.jpg", Uuid::new_v4()), only_if_unused: false };
        enqueue(&mut conn, &job, Duration::ZERO).await.unwrap();
    }
}

/// Storage that does not answer costs 30 seconds each time, so one failure must be enough for one round.
#[sqlx::test(migrations = "./migrations")]
async fn failing_storage_does_not_hold_up_other_work(db: PgPool) {
    let app = app(&db);
    let (me, other) = (person(&db, "viewer").await, person(&db, "other").await);
    delete_files(&db, 4).await;
    let (id, _) = post(&db, me, other).await;
    assert_eq!(call(&app, me, "DELETE", &format!("/posts/{id}"), None).await.0, NO_CONTENT);
    let storage = FakeStorage::start(&db, Vec::new()).await;
    storage.on(Method::DELETE, "SELECT 1", StatusCode::SERVICE_UNAVAILABLE);
    let worker = Worker::new(db.clone(), Some(storage.store()), None, None);
    let tries = "SELECT sum(attempts) FROM jobs WHERE kind = 'DELETE_OBJECT'";
    for round in 1..=2 {
        worker.tick().await;
        assert_eq!(count(&db, tries).await, round);
        assert_eq!(count(&db, "SELECT count(*) FROM posts WHERE caption IS NULL").await, 1);
    }
    // The four files and the one of the post are still to be deleted, however often it has failed (C8).
    storage.on(Method::DELETE, "SELECT 1", StatusCode::NO_CONTENT);
    run(&db, "UPDATE jobs SET run_after = now(), attempts = 500").await;
    worker.tick().await;
    assert_eq!(count(&db, "SELECT count(*) FROM jobs").await, 0);
}

/// A deletion that is accepted during a long round is logged before the next job.
#[sqlx::test(migrations = "./migrations")]
async fn a_long_round_still_logs_new_deletions(db: PgPool) {
    delete_files(&db, 2).await;
    let storage = FakeStorage::start(&db, Vec::new()).await;
    let accept = "INSERT INTO jobs (kind, payload)
        VALUES ('ERASE_CONTENT', jsonb_build_object('id', gen_random_uuid()))";
    storage.on(Method::DELETE, accept, StatusCode::NO_CONTENT);
    let path = log_file();
    Worker::new(db.clone(), Some(storage.store()), None, Some(path.clone())).tick().await;
    assert_eq!(std::fs::read_to_string(&path).unwrap_or_default().lines().count(), 2);
    assert_eq!(count(&db, "SELECT count(*) FROM jobs").await, 0);
    std::fs::remove_file(path).unwrap();
}

/// The first of two equal requests uses up the picture while the second one waits for its turn.
#[sqlx::test(migrations = "./migrations")]
async fn a_repeated_avatar_whose_file_is_gone_gets_the_first_result(db: PgPool) {
    let storage = FakeStorage::start(&db, Vec::new()).await;
    let app = app_with(&db, storage.store());
    let me = person(&db, "viewer").await;
    let (media, _) = ready_media(&db, me).await;
    let set = async || call(&app, me, "PUT", "/me/avatar", Some(json!({ "mediaId": media }))).await;
    storage.on(Method::GET, "SELECT 1", StatusCode::NOT_FOUND);
    assert_eq!(set().await.0, StatusCode::UNPROCESSABLE_ENTITY);
    let used = "UPDATE profiles SET avatar_object_key = 'avatars/first.jpg',
        avatar_version = (SELECT id FROM post_media)";
    storage.on(Method::GET, used, StatusCode::NOT_FOUND);
    let (status, profile) = set().await;
    assert_eq!((status, &profile["avatarVersion"]), (OK, &json!(media)));
}

/// The audience is tested together with the one of posts in `posts.rs`.
#[sqlx::test(migrations = "./migrations")]
async fn being_found_needs_the_current_revision_and_hiding_never_does(db: PgPool) {
    let app = app(&db);
    let me = person(&db, "viewer").await;
    let change = |body: Value| call(&app, me, "PATCH", "/me", Some(body));
    let state = async || {
        let (_, me) = call(&app, me, "GET", "/me", None).await;
        let values = ["searchable", "defaultVisibility", "privacyRevision", "wordsRevision"];
        json!(values.map(|name| me[name].clone()))
    };
    assert_eq!(state().await, json!([true, "ONLY_ME", 1, 1]));
    // The name is saved first. The slow switch from the same screen still arrives.
    assert_eq!(change(json!({ "wordsRevision": 1, "displayName": "New" })).await.0, OK);
    assert_eq!(change(json!({ "privacyRevision": 1, "searchable": false })).await.0, OK);
    assert_eq!(state().await, json!([false, "ONLY_ME", 2, 2]));

    let privacy = json!([{ "field": "privacyRevision", "reason": "outdated" }]);
    for (body, revision) in [
        (json!({ "privacyRevision": 1, "searchable": true }), 2),
        (json!({ "searchable": true }), 2),
        // Of two values, one wider one is enough. The other one is chosen all the same, so it counts.
        (json!({ "privacyRevision": 1, "searchable": false, "defaultVisibility": "FRIENDS" }), 3),
        (json!({ "privacyRevision": 1, "searchable": true, "defaultVisibility": "ONLY_ME" }), 4),
    ] {
        let (status, problem) = change(body).await;
        assert_eq!((status, &problem["fields"]), (StatusCode::CONFLICT, &privacy));
        assert_eq!(state().await, json!([false, "ONLY_ME", revision, 2]));
    }
    // The same value again, without a revision, makes every older request outdated.
    assert_eq!(change(json!({ "searchable": false, "defaultVisibility": "ONLY_ME" })).await.0, OK);
    assert_eq!(change(json!({ "privacyRevision": 4, "searchable": true })).await.0, StatusCode::CONFLICT);
    assert_eq!(change(json!({ "privacyRevision": 5, "searchable": true })).await.0, OK);
    assert_eq!(state().await, json!([true, "ONLY_ME", 6, 2]));
}

#[sqlx::test(migrations = "./migrations")]
async fn a_new_picture_makes_no_change_outdated(db: PgPool) {
    let app = app(&db);
    let me = person(&db, "viewer").await;
    sqlx::query(
        "UPDATE profiles SET avatar_object_key = 'avatars/x.jpg', avatar_version = 'x' WHERE id = $1",
    )
    .bind(me)
    .execute(&db)
    .await
    .unwrap();
    let (_, without) = call(&app, me, "DELETE", "/me/avatar", None).await;
    assert_eq!((&without["wordsRevision"], &without["privacyRevision"]), (&json!(1), &json!(1)));
}
