//! Needs the services in `compose.test.yml`. Each test gets its own empty database.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::{collections::HashSet, sync::Arc};

use axum::{Router, http::StatusCode};
use common::*;
use fitness_api::{App, auth::Verifier, jobs::Worker, posts::NEWEST, reports};
use serde_json::{Value, json};
use sqlx::{PgPool, Row};
use uuid::Uuid;

const OK: StatusCode = StatusCode::OK;
const CREATED: StatusCode = StatusCode::CREATED;
const DONE: StatusCode = StatusCode::NO_CONTENT;
const HIDDEN: StatusCode = StatusCode::NOT_FOUND;
const REFUSED: StatusCode = StatusCode::FORBIDDEN;
const CONFLICT: StatusCode = StatusCode::CONFLICT;
const INVALID: StatusCode = StatusCode::UNPROCESSABLE_ENTITY;
const MALFORMED: StatusCode = StatusCode::BAD_REQUEST;

async fn call(app: &Router, who: Uuid, method: &str, path: &str, body: Option<Value>) -> (StatusCode, Value) {
    send(app, method, &format!("/api/v1{path}"), Some(&token(who)), body).await
}

async fn run(db: &PgPool, sql: &'static str, ids: &[Uuid]) {
    let mut query = sqlx::query(sql);
    for id in ids {
        query = query.bind(id);
    }
    query.execute(db).await.unwrap();
}

async fn count(db: &PgPool, sql: &'static str) -> i64 {
    sqlx::query_scalar(sql).fetch_one(db).await.unwrap()
}

/// A checked picture. No file is stored, because these tests do not open it.
async fn picture(db: &PgPool, owner: Uuid) -> Uuid {
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO post_media (id, owner_id, object_key, status, content_type, byte_size, width, height)
         VALUES ($1, $2, 'media/' || $1::text, 'READY', 'image/jpeg', 10, 40, 20)",
    )
    .bind(id)
    .bind(owner)
    .execute(db)
    .await
    .unwrap();
    id
}

/// A post that is `age` seconds old, with one picture.
async fn old_post(db: &PgPool, author: Uuid, visibility: &str, age: i32) -> Uuid {
    let (id, media) = (Uuid::new_v4(), picture(db, author).await);
    // The group is one that nobody is in.
    sqlx::query(
        "INSERT INTO posts (id, author_id, visibility, caption, published_at, group_id)
         VALUES ($1, $2, $3, 'Invented caption', date_trunc('hour', now()) - $4 * interval '1 second',
           CASE WHEN $3 = 'SELECTED_GROUP' THEN gen_random_uuid() END)",
    )
    .bind(id)
    .bind(author)
    .bind(visibility)
    .bind(age)
    .execute(db)
    .await
    .unwrap();
    run(db, "UPDATE post_media SET post_id = $1 WHERE id = $2", &[id, media]).await;
    id
}

async fn comment(db: &PgPool, post: Uuid, writer: Uuid) -> Uuid {
    let id = Uuid::new_v4();
    run(
        db,
        "INSERT INTO comments (id, post_id, author_id, body) VALUES ($1, $2, $3, 'Invented comment')",
        &[id, post, writer],
    )
    .await;
    id
}

async fn close(db: &PgPool, owner: Uuid, member: Uuid) {
    run(db, "INSERT INTO close_friends (owner_id, member_id) VALUES ($1, $2)", &[owner, member]).await;
}

async fn friends(db: &PgPool, one: &str, other: &str) -> (Uuid, Uuid) {
    let pair = (person(db, one).await, person(db, other).await);
    relate(db, pair.0, pair.1, "ACCEPTED").await;
    pair
}

fn ids(page: &Value) -> Vec<Uuid> {
    page["items"].as_array().unwrap().iter().map(|item| id_of(&item["id"])).collect()
}

fn id_of(value: &Value) -> Uuid {
    value.as_str().unwrap().parse().unwrap()
}

async fn feed(app: &Router, who: Uuid) -> Vec<Uuid> {
    let (status, page) = call(app, who, "GET", "/feed", None).await;
    assert_eq!(status, OK, "{page}");
    ids(&page)
}

fn new_post(id: Uuid, media: Uuid) -> Value {
    json!({ "id": id, "mediaIds": [media] })
}

/// The author and the seven other signed-in viewers of the security model.
async fn viewers(db: &PgPool) -> Vec<(&'static str, Uuid)> {
    let mut all = Vec::new();
    for name in ["author", "close", "friend", "pending", "former", "stranger", "blocked", "blocker"] {
        all.push((name, person(db, name).await));
    }
    let id = |name: &str| all.iter().find(|v| v.0 == name).unwrap().1;
    let author = id("author");
    // The other rows of blocked people and former friends stay, so that each rule is tested alone.
    for name in ["close", "friend", "blocked", "blocker"] {
        relate(db, author, id(name), "ACCEPTED").await;
    }
    relate(db, author, id("pending"), "PENDING").await;
    for name in ["close", "former", "blocked", "blocker"] {
        close(db, author, id(name)).await;
    }
    block(db, author, id("blocked")).await;
    block(db, id("blocker"), author).await;
    all
}

#[sqlx::test(migrations = "./migrations")]
async fn every_route_follows_the_same_rule_for_every_viewer(db: PgPool) {
    let app = app(&db);
    let viewers = viewers(&db).await;
    let author = viewers[0].1;
    for (visibility, allowed) in [
        ("ONLY_ME", &["author"][..]),
        ("FRIENDS", &["author", "close", "friend"]),
        ("CLOSE_FRIENDS", &["author", "close"]),
        ("SELECTED_GROUP", &["author"]),
    ] {
        let post = old_post(&db, author, visibility, 10).await;
        let said = comment(&db, post, author).await;
        for (name, viewer) in &viewers {
            let (is_author, sees) = (*name == "author", allowed.contains(name));
            let either = |yes: StatusCode| if sees { yes } else { HIDDEN };
            let not_own = |yes: StatusCode| match (sees, is_author) {
                (false, _) => HIDDEN,
                (true, true) => CONFLICT,
                (true, false) => yes,
            };
            let only_author = |yes: StatusCode| match (sees, is_author) {
                (false, _) => HIDDEN,
                (true, true) => yes,
                (true, false) => REFUSED,
            };
            let own_comment = Uuid::new_v4();
            let report =
                |kind: &str, id: Uuid| json!({ "targetKind": kind, "targetId": id, "reason": "SPAM" });
            let path = |rest: &str| format!("/posts/{post}{rest}");
            let steps = [
                ("GET", path(""), None, either(OK)),
                ("GET", path("/comments"), None, either(OK)),
                (
                    "POST",
                    path("/comments"),
                    Some(json!({ "id": own_comment, "body": "Hello" })),
                    either(CREATED),
                ),
                ("DELETE", format!("/comments/{own_comment}"), None, either(DONE)),
                ("PUT", path("/reaction"), Some(json!({ "kind": "FIRE" })), either(OK)),
                ("DELETE", path("/reaction"), None, either(OK)),
                ("PUT", path("/hidden"), None, not_own(DONE)),
                ("DELETE", path("/hidden"), None, not_own(DONE)),
                ("POST", "/reports".into(), Some(report("POST", post)), not_own(DONE)),
                ("POST", "/reports".into(), Some(report("COMMENT", said)), not_own(DONE)),
                (
                    "PATCH",
                    path(""),
                    Some(json!({ "wordsRevision": 1, "caption": "Changed" })),
                    only_author(OK),
                ),
            ];
            for (method, path, body, expected) in steps {
                let (status, answer) = call(&app, *viewer, method, &path, body.clone()).await;
                assert_eq!(status, expected, "{visibility} {name} {method} {path} {answer}");
                if status == HIDDEN {
                    // The same answer as for something that does not exist.
                    let nothing = Uuid::new_v4().to_string();
                    let text = |id: Uuid| id.to_string();
                    let path = path.replace(&text(post), &nothing);
                    let body = body.map(|b| {
                        let b = b.to_string().replace(&text(post), &nothing).replace(&text(said), &nothing);
                        serde_json::from_str(&b).unwrap()
                    });
                    assert_eq!(call(&app, *viewer, method, &path, body).await, (status, answer));
                }
                assert_eq!(
                    send(&app, method, &format!("/api/v1{path}"), None, None).await.0,
                    StatusCode::UNAUTHORIZED
                );
            }
            assert_eq!(feed(&app, *viewer).await.contains(&post), sees, "{visibility} {name}");
            let (status, page) = call(&app, *viewer, "GET", &format!("/users/{author}/posts"), None).await;
            if name.starts_with("block") {
                assert_eq!(status, HIDDEN);
            } else {
                assert_eq!((status, ids(&page).contains(&post)), (OK, sees), "{visibility} {name}");
            }
        }
        // Nothing was stored for those who were refused, and only the author can delete.
        assert_eq!(count(&db, "SELECT count(*) FROM comments").await, 1);
        for (name, viewer) in viewers.iter().rev() {
            let expected = match (*name, allowed.contains(name)) {
                ("author", _) => DONE,
                (_, true) => REFUSED,
                _ => HIDDEN,
            };
            let (status, _) = call(&app, *viewer, "DELETE", &format!("/posts/{post}"), None).await;
            assert_eq!(status, expected, "{visibility} {name}");
        }
        assert_eq!(call(&app, author, "GET", &format!("/posts/{post}"), None).await.0, HIDDEN);
        assert_eq!(call(&app, author, "DELETE", &format!("/posts/{post}"), None).await.0, HIDDEN);
        assert!(feed(&app, author).await.is_empty());
        run(&db, "DELETE FROM posts WHERE id = $1", &[post]).await;
    }
    assert_eq!(count(&db, "SELECT count(*) FROM jobs WHERE kind = 'ERASE_POST'").await, 4);
    assert_eq!(send(&app, "GET", "/api/v1/feed", None, None).await.0, StatusCode::UNAUTHORIZED);
}

#[sqlx::test(migrations = "./migrations")]
async fn a_new_post_is_private_and_a_repeat_returns_the_first(db: PgPool) {
    let app = app(&db);
    let (author, friend) = friends(&db, "author", "friend").await;
    let (id, media) = (Uuid::new_v4(), picture(&db, author).await);
    let (status, first) = call(&app, author, "POST", "/posts", Some(new_post(id, media))).await;
    assert_eq!(status, CREATED, "{first}");
    assert_eq!(first["visibility"], "ONLY_ME");
    assert_eq!(first["caption"], Value::Null);
    assert_eq!(first["media"], json!([{ "mediaId": media, "width": 40, "height": 20 }]));
    assert_eq!((&first["reactions"], &first["myReaction"]), (&json!([]), &Value::Null));
    assert_eq!((&first["commentCount"], &first["author"]["username"]), (&json!(0), &json!("author")));
    let age = now() * 1000 - first["publishedAtMs"].as_i64().unwrap();
    assert!((-5000..60_000).contains(&age), "{age}");
    assert!(feed(&app, friend).await.is_empty());

    // The repeat may differ. The first result stays.
    let repeat =
        json!({ "id": id, "mediaIds": [Uuid::new_v4()], "caption": "Other", "visibility": "FRIENDS" });
    assert_eq!(call(&app, author, "POST", "/posts", Some(repeat)).await, (CREATED, first));
    assert!(feed(&app, friend).await.is_empty());
}

#[sqlx::test(migrations = "./migrations")]
async fn simultaneous_requests_make_one_post(db: PgPool) {
    let app = app(&db);
    let author = person(&db, "author").await;
    let (id, media) = (Uuid::new_v4(), picture(&db, author).await);
    let send_all = |bodies: Vec<Value>| {
        let tasks: Vec<_> = bodies
            .into_iter()
            .map(|body| {
                let app = app.clone();
                tokio::spawn(async move { call(&app, author, "POST", "/posts", Some(body)).await })
            })
            .collect();
        async move {
            let mut answers = Vec::new();
            for task in tasks {
                answers.push(task.await.unwrap());
            }
            answers
        }
    };
    let answers = send_all(vec![new_post(id, media); 8]).await;
    assert!(answers.iter().all(|answer| *answer == answers[0] && answer.0 == CREATED), "{answers:?}");
    assert_eq!(count(&db, "SELECT count(*) FROM posts").await, 1);

    // One picture and several IDs: one post gets it, and the others leave nothing behind.
    let media = picture(&db, author).await;
    let answers = send_all((0..8).map(|_| new_post(Uuid::new_v4(), media)).collect()).await;
    assert_eq!(answers.iter().filter(|a| a.0 == CREATED).count(), 1);
    assert_eq!(answers.iter().filter(|a| a.0 == INVALID).count(), 7);
    assert_eq!(count(&db, "SELECT count(*) FROM posts").await, 2);
}

#[sqlx::test(migrations = "./migrations")]
async fn wrong_posts_are_refused(db: PgPool) {
    let app = app(&db);
    let (author, other) = (person(&db, "author").await, person(&db, "other").await);
    let (free, foreign, used) =
        (picture(&db, author).await, picture(&db, other).await, picture(&db, author).await);
    let taken = Uuid::new_v4();
    assert_eq!(call(&app, author, "POST", "/posts", Some(new_post(taken, used))).await.0, CREATED);
    let waiting = Uuid::new_v4();
    run(
        &db,
        "INSERT INTO post_media (id, owner_id, object_key, status, content_type)
         VALUES ($1, $2, $1::text, 'AWAITING_UPLOAD', 'image/jpeg')",
        &[waiting, author],
    )
    .await;
    for media in [foreign, used, waiting, Uuid::new_v4()] {
        let (status, problem) =
            call(&app, author, "POST", "/posts", Some(new_post(Uuid::new_v4(), media))).await;
        assert_eq!(status, INVALID);
        assert_eq!(problem["fields"], json!([{ "field": "mediaIds", "reason": "notReady" }]));
    }

    let body = |change: Value| {
        let mut body = new_post(Uuid::new_v4(), free);
        body.as_object_mut().unwrap().extend(change.as_object().unwrap().clone());
        body
    };
    for (change, expected) in [
        (json!({ "mediaIds": [] }), INVALID),
        (json!({ "mediaIds": [free, free] }), INVALID),
        (json!({ "caption": "ă".repeat(1001) }), INVALID),
        (json!({ "caption": "a\u{7}b" }), INVALID),
        (json!({ "visibility": "SELECTED_GROUP" }), INVALID),
        (json!({ "visibility": "PUBLIC" }), MALFORMED),
        (json!({ "heartRate": 120 }), MALFORMED),
        (json!({ "id": "x" }), MALFORMED),
    ] {
        let (status, problem) = call(&app, author, "POST", "/posts", Some(body(change.clone()))).await;
        assert_eq!((status, &problem["code"]), (expected, &json!("VALIDATION")), "{change}");
    }

    // Someone else's ID: first all other checks, then a conflict that says nothing more.
    let (status, _) = call(&app, other, "POST", "/posts", Some(new_post(taken, free))).await;
    assert_eq!(status, INVALID);
    let (status, problem) = call(&app, other, "POST", "/posts", Some(new_post(taken, foreign))).await;
    assert_eq!((status, problem.get("fields")), (CONFLICT, None));
    // The same after that post was deleted (C7).
    sqlx::query("UPDATE posts SET deleted_at = now() WHERE id = $1").bind(taken).execute(&db).await.unwrap();
    let again = call(&app, other, "POST", "/posts", Some(new_post(taken, foreign))).await;
    assert_eq!(again, (status, problem));
    // The failed attempts did not use up the pictures.
    for (person, media) in [(author, free), (other, foreign)] {
        let long = json!({ "id": Uuid::new_v4(), "mediaIds": [media], "caption": "ă".repeat(1000) });
        assert_eq!(call(&app, person, "POST", "/posts", Some(long)).await.0, CREATED);
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn the_id_of_a_deleted_or_removed_post_cannot_be_used_again(db: PgPool) {
    let app = app(&db);
    let author = person(&db, "author").await;
    let post = old_post(&db, author, "FRIENDS", 1).await;
    let media = picture(&db, author).await;
    assert_eq!(call(&app, author, "DELETE", &format!("/posts/{post}"), None).await.0, DONE);
    assert_eq!(call(&app, author, "POST", "/posts", Some(new_post(post, media))).await.0, HIDDEN);
    run(&db, "UPDATE posts SET deleted_at = NULL, removed_by_moderation_at = now() WHERE id = $1", &[post])
        .await;
    assert_eq!(call(&app, author, "POST", "/posts", Some(new_post(post, media))).await.0, HIDDEN);
    assert_eq!(
        call(&app, author, "PATCH", &format!("/posts/{post}"), Some(json!({ "visibility": "ONLY_ME" })))
            .await
            .0,
        HIDDEN
    );
    assert_eq!(call(&app, author, "DELETE", &format!("/posts/{post}"), None).await.0, HIDDEN);
    assert!(feed(&app, author).await.is_empty());
}

#[sqlx::test(migrations = "./migrations")]
async fn changes_apply_at_the_next_request(db: PgPool) {
    let app = app(&db);
    let (author, friend) = friends(&db, "author", "friend").await;
    let post = old_post(&db, author, "FRIENDS", 1).await;
    let path = format!("/posts/{post}");
    // Every change is based on the current state.
    let change = |mut body: Value| {
        let (app, path) = (&app, &path);
        async move {
            let now = call(app, author, "GET", path, None).await.1;
            for name in ["wordsRevision", "privacyRevision"] {
                body[name] = now[name].clone();
            }
            call(app, author, "PATCH", path, Some(body)).await
        }
    };

    // Only the author learns the audience.
    assert_eq!(call(&app, author, "GET", &path, None).await.1["visibility"], "FRIENDS");
    assert_eq!(call(&app, friend, "GET", &path, None).await.1["visibility"], Value::Null);
    let (_, page) = call(&app, friend, "GET", "/feed", None).await;
    assert_eq!(page["items"][0]["visibility"], Value::Null);

    let (status, changed) = change(json!({ "caption": " New\ntext " })).await;
    assert_eq!((status, &changed["caption"]), (OK, &json!("New\ntext")));
    let (_, same) = change(json!({ "caption": null, "visibility": null })).await;
    assert_eq!(same, changed);
    assert_eq!(change(json!({ "caption": "x".repeat(1001) })).await.0, INVALID);
    assert_eq!(change(json!({ "mediaIds": [] })).await.0, MALFORMED);
    let (_, emptied) = change(json!({ "caption": "  " })).await;
    assert_eq!((&emptied["caption"], &emptied["visibility"]), (&Value::Null, &json!("FRIENDS")));

    let sees = |expected: bool| {
        let (app, path) = (&app, &path);
        async move {
            let status = if expected { OK } else { HIDDEN };
            assert_eq!(call(app, friend, "GET", path, None).await.0, status);
            assert_eq!(feed(app, friend).await.contains(&post), expected);
        }
    };
    sees(true).await;
    change(json!({ "visibility": "CLOSE_FRIENDS" })).await;
    sees(false).await;
    close(&db, author, friend).await;
    sees(true).await;
    change(json!({ "visibility": "ONLY_ME" })).await;
    sees(false).await;
    change(json!({ "visibility": "FRIENDS" })).await;
    sees(true).await;
    // The friendship ends, then starts again, and then the author asks for deletion.
    run(&db, "UPDATE friendships SET status = 'DECLINED' WHERE user_low IN ($1, $2)", &[author, friend])
        .await;
    sees(false).await;
    run(&db, "UPDATE friendships SET status = 'ACCEPTED' WHERE user_low IN ($1, $2)", &[author, friend])
        .await;
    sees(true).await;
    run(&db, "UPDATE profiles SET deletion_requested_at = now() WHERE id = $1", &[author]).await;
    sees(false).await;
    assert_eq!(call(&app, friend, "GET", &format!("/users/{author}/posts"), None).await.0, HIDDEN);
    assert_eq!(call(&app, author, "GET", "/feed", None).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(call(&app, Uuid::new_v4(), "GET", "/feed", None).await.0, StatusCode::UNAUTHORIZED);
}

/// Reads a list to its end and publishes something new after each page.
async fn read_all(app: &Router, who: Uuid, path: &str, limit: usize, add: impl AsyncFn()) -> Vec<Uuid> {
    let (mut all, mut cursor) = (Vec::new(), String::new());
    loop {
        let (status, page) = call(app, who, "GET", &format!("{path}?limit={limit}{cursor}"), None).await;
        assert_eq!(status, OK);
        let found = ids(&page);
        assert!(found.len() <= limit);
        all.extend(found);
        let Some(next) = page["nextCursor"].as_str() else { return all };
        cursor = format!("&cursor={next}");
        add().await;
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn paging_shows_each_post_once(db: PgPool) {
    let app = app(&db);
    let (viewer, friend) = friends(&db, "viewer", "friend").await;
    let stranger = person(&db, "stranger").await;
    let mut expected = Vec::new();
    for n in 0..45 {
        // Groups of nine posts have exactly the same time, across both people.
        let author = if n % 2 == 0 { friend } else { viewer };
        expected.push((n / 9, old_post(&db, author, "FRIENDS", n / 9).await));
        old_post(&db, stranger, "FRIENDS", n / 9).await;
        old_post(&db, friend, "ONLY_ME", n / 9).await;
    }
    expected.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.cmp(&a.1)));
    let expected: Vec<Uuid> = expected.into_iter().map(|(_, id)| id).collect();
    for limit in [1, 4, 20, 44, 45, 50] {
        // New posts are an hour newer than all others, also when the clock passes the hour.
        let read = read_all(&app, viewer, "/feed", limit, async || {
            old_post(&db, friend, "FRIENDS", -3600).await;
        });
        assert_eq!(read.await, expected, "limit {limit}");
        run(&db, "DELETE FROM posts WHERE published_at > now()", &[]).await;
    }
    let own = read_all(&app, viewer, &format!("/users/{friend}/posts"), 5, async || {}).await;
    assert_eq!(own.len(), 23);

    let (_, page) = call(&app, viewer, "GET", "/feed", None).await;
    assert_eq!(ids(&page).len(), 20);
    let (_, page) = call(&app, viewer, "GET", "/feed?limit=500", None).await;
    assert_eq!((ids(&page).len(), &page["nextCursor"]), (45, &Value::Null));
    let place = |micros: i64| fitness_api::shared::Cursor { micros, id: Uuid::nil() }.encode();
    for bad in [
        "cursor=x".into(),
        "limit=x".into(),
        format!("cursor={}", place(i64::MAX)),
        format!("cursor={}", place(-1)),
    ] {
        let post = old_post(&db, viewer, "ONLY_ME", 1).await;
        for path in ["/feed".into(), format!("/users/{friend}/posts"), format!("/posts/{post}/comments")] {
            let (status, problem) = call(&app, viewer, "GET", &format!("{path}?{bad}"), None).await;
            assert_eq!((status, &problem["code"]), (MALFORMED, &json!("VALIDATION")), "{path} {bad}");
        }
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn a_post_deleted_between_pages_moves_nothing(db: PgPool) {
    let app = app(&db);
    let author = person(&db, "author").await;
    let mut posts = Vec::new();
    for n in 0..5 {
        posts.push(old_post(&db, author, "ONLY_ME", n).await);
    }
    let (_, page) = call(&app, author, "GET", "/feed?limit=2", None).await;
    assert_eq!(ids(&page), posts[..2]);
    // Also when the deleted post is the one that the position names.
    for post in &posts[..3] {
        assert_eq!(call(&app, author, "DELETE", &format!("/posts/{post}"), None).await.0, DONE);
    }
    let next = format!("/feed?limit=2&cursor={}", page["nextCursor"].as_str().unwrap());
    assert_eq!(ids(&call(&app, author, "GET", &next, None).await.1), posts[3..]);
}

#[sqlx::test(migrations = "./migrations")]
async fn hiding_changes_only_ones_own_feed(db: PgPool) {
    let app = app(&db);
    let (author, viewer) = friends(&db, "author", "viewer").await;
    let other = person(&db, "other").await;
    relate(&db, author, other, "ACCEPTED").await;
    let posts = [old_post(&db, author, "FRIENDS", 1).await, old_post(&db, author, "FRIENDS", 2).await];
    let hidden = format!("/posts/{}/hidden", posts[0]);
    for _ in 0..2 {
        assert_eq!(call(&app, viewer, "PUT", &hidden, None).await.0, DONE);
    }
    assert_eq!(feed(&app, viewer).await, posts[1..]);
    // Still visible on the author's page, by its ID and to everyone else.
    let (_, page) = call(&app, viewer, "GET", &format!("/users/{author}/posts"), None).await;
    assert_eq!(ids(&page), posts);
    assert_eq!(call(&app, viewer, "GET", &format!("/posts/{}", posts[0]), None).await.0, OK);
    assert_eq!(feed(&app, author).await, posts);
    assert_eq!(feed(&app, other).await, posts);
    for _ in 0..2 {
        assert_eq!(call(&app, viewer, "DELETE", &hidden, None).await.0, DONE);
    }
    assert_eq!(feed(&app, viewer).await, posts);
}

#[sqlx::test(migrations = "./migrations")]
async fn counts_match_what_the_viewer_can_list(db: PgPool) {
    let app = app(&db);
    let author = person(&db, "author").await;
    let mut people = vec![("author", author)];
    for name in ["reader", "liked", "blocked", "blocker", "gone", "left"] {
        let id = person(&db, name).await;
        relate(&db, author, id, "ACCEPTED").await;
        people.push((name, id));
    }
    let id = |name: &str| people.iter().find(|p| p.0 == name).unwrap().1;
    let post = old_post(&db, author, "FRIENDS", 1).await;
    let mut comments = Vec::new();
    for (name, writer) in &people {
        comments.push((*name, comment(&db, post, *writer).await));
        let kind = if *name == "liked" { "HEART" } else { "CHEER" };
        let (status, _) =
            call(&app, *writer, "PUT", &format!("/posts/{post}/reaction"), Some(json!({ "kind": kind })))
                .await;
        assert_eq!(status, OK);
    }
    // One block with the reader in each direction, one with the author, one person being deleted.
    block(&db, id("reader"), id("blocked")).await;
    block(&db, id("blocker"), id("reader")).await;
    block(&db, author, id("left")).await;
    run(&db, "UPDATE profiles SET deletion_requested_at = now() WHERE id = $1", &[id("gone")]).await;
    let removed = comment(&db, post, id("liked")).await;
    run(&db, "UPDATE comments SET removed_by_moderation_at = now() WHERE id = $1", &[removed]).await;

    for (viewer, expected) in [
        ("author", &["author", "reader", "liked", "blocked", "blocker"][..]),
        ("reader", &["author", "reader", "liked"]),
        ("liked", &["author", "reader", "liked", "blocked", "blocker"]),
        ("blocked", &["author", "liked", "blocked", "blocker"]),
    ] {
        let (_, seen) = call(&app, id(viewer), "GET", &format!("/posts/{post}"), None).await;
        let (_, page) = call(&app, id(viewer), "GET", &format!("/posts/{post}/comments"), None).await;
        let listed: HashSet<Uuid> = ids(&page).into_iter().collect();
        for (writer, comment) in &comments {
            assert_eq!(listed.contains(comment), expected.contains(writer), "{viewer} {writer}");
        }
        assert_eq!(seen["commentCount"], json!(listed.len()), "{viewer}");
        let cheers = expected.len() - 1;
        let counts = json!([{ "kind": "CHEER", "count": cheers }, { "kind": "HEART", "count": 1 }]);
        assert_eq!(seen["reactions"], counts, "{viewer}");
        let mine = if viewer == "liked" { "HEART" } else { "CHEER" };
        assert_eq!(seen["myReaction"], mine);
        let (_, page) = call(&app, id(viewer), "GET", "/feed", None).await;
        assert_eq!(page["items"][0], seen, "{viewer}");
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn one_reaction_per_person(db: PgPool) {
    let app = app(&db);
    let (author, friend) = friends(&db, "author", "friend").await;
    let post = old_post(&db, author, "FRIENDS", 1).await;
    let path = format!("/posts/{post}/reaction");
    let mut tasks = Vec::new();
    for n in 0..10 {
        let (app, path) = (app.clone(), path.clone());
        let kind = ["CHEER", "STRONG", "FIRE", "HEART"][n % 4];
        tasks.push(tokio::spawn(async move {
            call(&app, friend, "PUT", &path, Some(json!({ "kind": kind }))).await.0
        }));
    }
    for task in tasks {
        assert_eq!(task.await.unwrap(), OK);
    }
    assert_eq!(count(&db, "SELECT count(*) FROM reactions").await, 1);
    let (_, seen) = call(&app, friend, "PUT", &path, Some(json!({ "kind": "STRONG" }))).await;
    assert_eq!(seen["myReaction"], "STRONG");
    assert_eq!(seen["reactions"], json!([{ "kind": "STRONG", "count": 1 }]));
    assert_eq!(call(&app, author, "GET", &format!("/posts/{post}"), None).await.1["myReaction"], Value::Null);
    assert_eq!(call(&app, friend, "PUT", &path, Some(json!({ "kind": "ANGRY" }))).await.0, MALFORMED);
    for _ in 0..2 {
        let (status, seen) = call(&app, friend, "DELETE", &path, None).await;
        assert_eq!((status, &seen["reactions"], &seen["myReaction"]), (OK, &json!([]), &Value::Null));
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn comments_are_stored_once_and_read_in_order(db: PgPool) {
    let app = app(&db);
    let (author, friend) = friends(&db, "author", "friend").await;
    let (post, other_post) =
        (old_post(&db, author, "FRIENDS", 1).await, old_post(&db, author, "FRIENDS", 2).await);
    let path = format!("/posts/{post}/comments");
    let body = json!({ "id": Uuid::new_v4(), "body": " Line one\nLine <b>two</b> " });
    let mut tasks = Vec::new();
    for _ in 0..8 {
        let (app, path, body) = (app.clone(), path.clone(), body.clone());
        tasks.push(tokio::spawn(async move { call(&app, friend, "POST", &path, Some(body)).await }));
    }
    let mut answers = Vec::new();
    for task in tasks {
        answers.push(task.await.unwrap());
    }
    assert!(answers.iter().all(|a| a.0 == CREATED && *a == answers[0]), "{answers:?}");
    let first = &answers[0].1;
    assert_eq!((&first["body"], &first["canDelete"]), (&json!("Line one\nLine <b>two</b>"), &json!(true)));
    assert_eq!(count(&db, "SELECT count(*) FROM comments").await, 1);

    // The same ID on another post or from another person.
    let elsewhere = format!("/posts/{other_post}/comments");
    assert_eq!(call(&app, friend, "POST", &elsewhere, Some(body.clone())).await.0, CONFLICT);
    let (status, problem) = call(&app, author, "POST", &path, Some(body.clone())).await;
    assert_eq!((status, problem.get("fields")), (CONFLICT, None));
    for (text, expected) in
        [("", INVALID), (" \n ", INVALID), (&"ă".repeat(501), INVALID), (&"ă".repeat(500), CREATED)]
    {
        let body = json!({ "id": Uuid::new_v4(), "body": text });
        assert_eq!(call(&app, author, "POST", &path, Some(body)).await.0, expected);
    }

    // Equal times, and a new comment between pages: it belongs at the end.
    run(&db, "DELETE FROM comments", &[]).await;
    let mut expected = Vec::new();
    for _ in 0..12 {
        expected.push(comment(&db, post, author).await);
    }
    run(&db, "UPDATE comments SET created_at = now() - interval '1 minute'", &[]).await;
    expected.sort();
    let late = std::sync::Mutex::new(Vec::new());
    let read = read_all(&app, friend, &path, 5, async || {
        let id = comment(&db, post, friend).await;
        late.lock().unwrap().push(id);
    })
    .await;
    expected.extend(late.into_inner().unwrap());
    assert_eq!(read, expected);
    let (_, page) = call(&app, friend, "GET", &path, None).await;
    let can_delete: Vec<_> =
        page["items"].as_array().unwrap().iter().map(|c| c["canDelete"] == json!(true)).collect();
    assert_eq!(can_delete.iter().filter(|yes| **yes).count(), read.len() - 12);
}

#[sqlx::test(migrations = "./migrations")]
async fn who_may_delete_a_comment(db: PgPool) {
    let app = app(&db);
    let (author, writer) = friends(&db, "author", "writer").await;
    let (friend, stranger) = (person(&db, "friend").await, person(&db, "stranger").await);
    relate(&db, author, friend, "ACCEPTED").await;
    let post = old_post(&db, author, "FRIENDS", 1).await;
    let said = comment(&db, post, writer).await;
    let path = format!("/comments/{said}");
    assert_eq!(call(&app, stranger, "DELETE", &path, None).await.0, HIDDEN);
    assert_eq!(call(&app, friend, "DELETE", &path, None).await.0, REFUSED);
    block(&db, writer, friend).await;
    assert_eq!(call(&app, friend, "DELETE", &path, None).await.0, HIDDEN);
    assert_eq!(call(&app, author, "DELETE", &path, None).await.0, DONE);
    assert_eq!(call(&app, author, "DELETE", &path, None).await.0, HIDDEN);

    // The author may delete a comment that a block hides. Writers keep the right after they lose access.
    let (first, second) = (comment(&db, post, writer).await, comment(&db, post, writer).await);
    block(&db, author, writer).await;
    assert_eq!(call(&app, author, "DELETE", &format!("/comments/{first}"), None).await.0, DONE);
    assert_eq!(call(&app, writer, "GET", &format!("/posts/{post}"), None).await.0, HIDDEN);
    assert_eq!(call(&app, writer, "DELETE", &format!("/comments/{second}"), None).await.0, DONE);
    assert_eq!(count(&db, "SELECT count(*) FROM comments").await, 0);
}

#[sqlx::test(migrations = "./migrations")]
async fn reports_are_stored_once_and_reveal_nothing(db: PgPool) {
    let app = app(&db);
    let (author, reporter) = friends(&db, "author", "reporter").await;
    let post = old_post(&db, author, "FRIENDS", 1).await;
    let (said, own) = (comment(&db, post, author).await, comment(&db, post, reporter).await);
    let report = |kind: &str, id: Uuid, reason: &str| json!({ "targetKind": kind, "targetId": id, "reason": reason, "details": "Invented details" });
    let app = &app;
    let ask = |body: Value| async move { call(app, reporter, "POST", "/reports", Some(body)).await.0 };
    for (kind, id) in [("USER", author), ("POST", post), ("COMMENT", said)] {
        assert_eq!(ask(report(kind, id, "PRIVACY")).await, DONE);
        assert_eq!(ask(report(kind, id, "SPAM")).await, DONE);
    }
    assert_eq!(count(&db, "SELECT count(*) FROM content_reports").await, 3);
    assert_eq!(count(&db, "SELECT count(*) FROM content_reports WHERE reason = 'PRIVACY'").await, 3);

    // A person who does not exist, blocked the reporter or is being deleted gives the same answer.
    let blocker = person(&db, "blocker").await;
    block(&db, blocker, reporter).await;
    for id in [Uuid::new_v4(), blocker] {
        assert_eq!(ask(report("USER", id, "OTHER")).await, DONE);
    }
    assert_eq!(count(&db, "SELECT count(*) FROM content_reports").await, 4);
    for (kind, id) in [("USER", reporter), ("COMMENT", own)] {
        assert_eq!(ask(report(kind, id, "OTHER")).await, CONFLICT);
    }
    for kind in ["POST", "COMMENT"] {
        assert_eq!(ask(report(kind, Uuid::new_v4(), "OTHER")).await, HIDDEN);
    }
    // A comment that a block hides cannot be reported.
    let hidden = comment(&db, post, blocker).await;
    assert_eq!(ask(report("COMMENT", hidden, "OTHER")).await, HIDDEN);
    let mut long = report("USER", author, "OTHER");
    long["details"] = json!("x".repeat(1001));
    assert_eq!(ask(long).await, INVALID);
    assert_eq!(ask(json!({ "targetKind": "USER", "targetId": author })).await, MALFORMED);

    // A new report about a closed one opens it again.
    run(&db, "UPDATE content_reports SET status = 'DISMISSED', resolved_at = now()", &[]).await;
    assert_eq!(ask(report("POST", post, "SPAM")).await, DONE);
    let open = "SELECT count(*) FROM content_reports
                WHERE status = 'OPEN' AND resolved_at IS NULL AND reason = 'SPAM'";
    assert_eq!(count(&db, open).await, 1);
    assert_eq!(count(&db, "SELECT count(*) FROM content_reports").await, 4);
}

fn operator(db: &PgPool) -> App {
    App {
        db: db.clone(),
        store: Some(store()),
        verifier: Arc::new(Verifier::refuse_all()),
        limits: Arc::default(),
        turns: Arc::default(),
        contact: None,
        admin_site: None,
        ai: no_ai(),
    }
}

async fn command(app: &App, args: &[&str]) -> Result<String, String> {
    let args: Vec<String> = args.iter().map(|arg| (*arg).to_owned()).collect();
    reports::run(app, &args).await.map_err(|error| error.to_string())
}

async fn add_report(db: &PgPool, reporter: Uuid, kind: &str, target: Uuid) -> String {
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO content_reports (reporter_id, target_kind, target_id, reason, details)
         VALUES ($1, $2, $3, 'HARASSMENT', E'First line\nreport   fake') RETURNING id",
    )
    .bind(reporter)
    .bind(kind)
    .bind(target)
    .fetch_one(db)
    .await
    .unwrap();
    id.to_string()
}

#[sqlx::test(migrations = "./migrations")]
async fn the_operator_lists_and_closes_reports(db: PgPool) {
    let (app, operator) = (app(&db), operator(&db));
    let (author, reporter) = friends(&db, "author", "reporter").await;
    let second = person(&db, "second").await;
    relate(&db, author, second, "ACCEPTED").await;
    assert_eq!(command(&operator, &["reports"]).await.unwrap(), "no open reports");

    let post = old_post(&db, author, "FRIENDS", 1).await;
    let said = comment(&db, post, author).await;
    let about_post = add_report(&db, reporter, "POST", post).await;
    let also_post = add_report(&db, second, "POST", post).await;
    let about_comment = add_report(&db, reporter, "COMMENT", said).await;
    let list = command(&operator, &["reports"]).await.unwrap();
    let places: Vec<_> =
        [&about_post, &also_post, &about_comment].map(|id| list.find(id.as_str()).unwrap()).into();
    assert!(places.is_sorted(), "{list}");
    for text in
        ["Invented caption", "Invented comment", "HARASSMENT", "First line", " UTC", &post.to_string()]
    {
        assert!(list.contains(text), "{text} in {list}");
    }
    // Text from people cannot start a line, and nobody learns who reported.
    assert!(!list.lines().any(|line| line.starts_with("report   fake")), "{list}");
    for secret in [reporter.to_string(), second.to_string(), "reporter".into(), "second".into()] {
        assert!(!list.contains(&secret), "{secret} in {list}");
    }

    let link = command(&operator, &["reports", &about_post, "--link"]).await.unwrap();
    assert!(link.contains("/media/media/") && link.contains("X-Amz-Expires=60&"));
    assert_eq!(
        command(&operator, &["reports", &about_comment, "--link"]).await.unwrap_err(),
        "this report has no picture"
    );

    // Wrong commands change nothing.
    let unknown = Uuid::new_v4().to_string();
    for args in [
        &["resolve", &about_post, "delete"][..],
        &["resolve", &about_post],
        &["resolve", "x", "remove"],
        &["resolve", &unknown, "remove"],
        &["reports", &unknown, "--link"],
        &["other"],
        &[],
    ] {
        assert!(command(&operator, args).await.is_err(), "{args:?}");
    }
    assert_eq!(command(&operator, &["reports"]).await.unwrap(), list);

    command(&operator, &["resolve", &about_comment, "dismiss"]).await.unwrap();
    let comments = format!("/posts/{post}/comments");
    assert_eq!(ids(&call(&app, reporter, "GET", &comments, None).await.1), [said]);
    // Removing closes both reports about the post, and hides it from everyone.
    command(&operator, &["resolve", &also_post, "remove"]).await.unwrap();
    for viewer in [author, reporter] {
        assert!(feed(&app, viewer).await.is_empty());
        assert_eq!(call(&app, viewer, "GET", &format!("/posts/{post}"), None).await.0, HIDDEN);
    }
    for closed in [&about_post, &also_post, &about_comment] {
        for action in ["dismiss", "remove"] {
            let refused = command(&operator, &["resolve", closed, action]).await.unwrap_err();
            assert_eq!(refused, "this report is already closed");
        }
    }
    assert_eq!(command(&operator, &["reports"]).await.unwrap(), "no open reports");
    assert_eq!(count(&db, "SELECT count(*) FROM content_reports WHERE status = 'ACTIONED'").await, 2);
    let later = "SELECT count(*) FROM jobs WHERE kind = 'ERASE_POST' AND payload->>'id' = (SELECT id::text FROM posts)
                 AND run_after BETWEEN now() + interval '13 days' AND now() + interval '14 days'";
    assert_eq!(count(&db, later).await, 1);
}

#[sqlx::test(migrations = "./migrations")]
async fn the_operator_removes_a_comment_and_clears_a_profile(db: PgPool) {
    let (app, operator) = (app(&db), operator(&db));
    let (author, reporter) = friends(&db, "author", "reporter").await;
    let post = old_post(&db, author, "FRIENDS", 1).await;
    let said = comment(&db, post, author).await;
    let about = add_report(&db, reporter, "COMMENT", said).await;
    command(&operator, &["resolve", &about, "remove"]).await.unwrap();
    for viewer in [author, reporter] {
        let (_, seen) = call(&app, viewer, "GET", &format!("/posts/{post}"), None).await;
        assert_eq!(seen["commentCount"], 0);
        assert!(ids(&call(&app, viewer, "GET", &format!("/posts/{post}/comments"), None).await.1).is_empty());
    }
    // Repeating the first request does not bring it back.
    let again = json!({ "id": said, "body": "Invented comment" });
    assert_eq!(call(&app, author, "POST", &format!("/posts/{post}/comments"), Some(again)).await.0, HIDDEN);
    // Its text is erased after two weeks, and other comments stay.
    comment(&db, post, author).await;
    for (age, left) in [("13 days 23 hours", 2), ("14 days 1 minute", 1)] {
        sqlx::query(
            "UPDATE comments SET removed_by_moderation_at = now() - $2::text::interval WHERE id = $1",
        )
        .bind(said)
        .bind(age)
        .execute(&db)
        .await
        .unwrap();
        Worker::new(db.clone(), Some(store()), None, None).tick().await;
        assert_eq!(count(&db, "SELECT count(*) FROM comments").await, left, "{age}");
    }
    run(&db, "DELETE FROM comments", &[]).await;

    run(
        &db,
        "UPDATE profiles SET display_name = 'Bad name', bio = 'Bad bio', avatar_object_key = 'avatars/x',
           avatar_version = 'x' WHERE id = $1",
        &[author],
    )
    .await;
    let about = add_report(&db, reporter, "USER", author).await;
    let list = command(&operator, &["reports"]).await.unwrap();
    assert!(list.contains("Bad name") && list.contains("Bad bio") && list.contains("--link"), "{list}");
    assert!(command(&operator, &["reports", &about, "--link"]).await.unwrap().contains("avatars/x"));
    command(&operator, &["resolve", &about, "remove"]).await.unwrap();
    let (_, seen) = call(&app, reporter, "GET", &format!("/posts/{post}"), None).await;
    assert_eq!(
        (&seen["author"]["displayName"], &seen["author"]["avatarVersion"]),
        (&json!("author"), &Value::Null)
    );
    let left = "SELECT count(*) FROM profiles WHERE bio IS NOT NULL OR avatar_object_key IS NOT NULL";
    assert_eq!(count(&db, left).await, 0);
    // An older change that is still on its way does not bring the removed text back.
    let late = Some(json!({ "wordsRevision": 1, "bio": "Bad bio" }));
    assert_eq!(call(&app, author, "PATCH", "/me", late).await.0, CONFLICT);
    let job = "SELECT count(*) FROM jobs WHERE kind = 'DELETE_OBJECT' AND payload->>'key' = 'avatars/x'";
    assert_eq!(count(&db, job).await, 1);

    // The author deleted the reported post first.
    let about = add_report(&db, reporter, "POST", post).await;
    assert_eq!(call(&app, author, "DELETE", &format!("/posts/{post}"), None).await.0, DONE);
    let list = command(&operator, &["reports"]).await.unwrap();
    assert!(list.contains("no longer available") && !list.contains("Invented caption"), "{list}");
    assert!(command(&operator, &["resolve", &about, "remove"]).await.is_err());
    command(&operator, &["resolve", &about, "dismiss"]).await.unwrap();
}

/// 100 friends and 100 strangers with 100 posts each. The feed must not read the posts of strangers.
#[sqlx::test(migrations = "./migrations")]
async fn the_feed_reads_only_a_few_posts_of_each_friend(db: PgPool) {
    let app = app(&db);
    let viewer = person(&db, "viewer").await;
    for sql in [
        "INSERT INTO profiles (id, username, display_name, adult_confirmed_at, terms_version, terms_accepted_at)
         SELECT gen_random_uuid(), 'made.' || n, 'Made ' || n, now(), 'test', now() FROM generate_series(1, 200) n",
        "INSERT INTO posts (id, author_id, visibility, published_at)
         SELECT gen_random_uuid(), u.id, (ARRAY['FRIENDS','CLOSE_FRIENDS','ONLY_ME'])[1 + n % 3],
           now() - random() * interval '90 days'
         FROM profiles u, generate_series(1, 100) n WHERE u.username LIKE 'made.%'",
        "INSERT INTO comments (id, post_id, author_id, body)
         SELECT gen_random_uuid(), p.id, p.author_id, 'Made' FROM posts p, generate_series(1, 3)",
    ] {
        run(&db, sql, &[]).await;
    }
    run(
        &db,
        "INSERT INTO friendships (user_low, user_high, requested_by, status)
         SELECT LEAST(id, $1), GREATEST(id, $1), $1, 'ACCEPTED' FROM profiles
         WHERE username LIKE 'made.%' AND substr(username, 6)::int <= 100",
        &[viewer],
    )
    .await;
    run(&db, "ANALYZE", &[]).await;

    let mut connection = db.acquire().await.unwrap();
    // Prepared statements may get a plan for unknown values, so both kinds are checked.
    for mode in ["SET plan_cache_mode = force_custom_plan", "SET plan_cache_mode = force_generic_plan"] {
        sqlx::query(mode).execute(&mut *connection).await.unwrap();
        for (micros, id) in [(None, None), (Some((now() - 40 * 86_400) * 1_000_000), Some(Uuid::max()))] {
            let explain = sqlx::AssertSqlSafe(format!("EXPLAIN (ANALYZE, BUFFERS) {NEWEST}"));
            let rows = sqlx::query(explain)
                .bind(viewer)
                .bind::<Option<i64>>(micros)
                .bind::<Option<Uuid>>(id)
                .bind(21_i64)
                .bind(None::<Uuid>)
                .fetch_all(&mut *connection)
                .await
                .unwrap();
            let plan: Vec<String> = rows.iter().map(|row| row.get(0)).collect();
            let plan = plan.join("\n");
            assert!(plan.contains("posts_author_idx") && !plan.contains("Seq Scan on posts"), "{plan}");
        }
    }
    drop(connection);

    let mut seen = HashSet::new();
    let mut cursor = String::new();
    for _ in 0..20 {
        let (_, page) = call(&app, viewer, "GET", &format!("/feed?limit=50{cursor}"), None).await;
        seen.extend(ids(&page));
        cursor = format!("&cursor={}", page["nextCursor"].as_str().unwrap());
    }
    assert_eq!(seen.len(), 1000);
}

#[sqlx::test(migrations = "./migrations")]
async fn too_many_posts_comments_and_reports_are_refused(db: PgPool) {
    let app = app(&db);
    let (author, friend) = friends(&db, "author", "friend").await;
    let post = old_post(&db, author, "FRIENDS", 1).await;
    // Refused requests count too, so nothing has to be stored.
    let comments = format!("/posts/{post}/comments");
    for (path, uses) in [("/posts", 30), (comments.as_str(), 30), ("/reports", 20)] {
        for _ in 0..uses {
            assert_eq!(call(&app, friend, "POST", path, Some(json!({}))).await.0, MALFORMED);
        }
        let (status, problem) = call(&app, friend, "POST", path, Some(json!({}))).await;
        assert_eq!((status, &problem["code"]), (StatusCode::TOO_MANY_REQUESTS, &json!("RATE_LIMITED")));
    }
    assert_eq!(call(&app, friend, "GET", &comments, None).await.0, OK);
    assert_eq!(call(&app, author, "POST", &comments, Some(json!({}))).await.0, MALFORMED);
}

/// Audiences from the narrowest to the widest, each stored and then asked for with every kind of revision.
#[sqlx::test(migrations = "./migrations")]
async fn only_a_wider_audience_needs_the_current_revision(db: PgPool) {
    let app = app(&db);
    let author = person(&db, "author").await;
    let post = old_post(&db, author, "ONLY_ME", 1).await;
    let audiences = ["ONLY_ME", "CLOSE_FRIENDS", "FRIENDS"];
    for (path, field, table) in
        [(format!("/posts/{post}"), "visibility", "posts"), ("/me".into(), "defaultVisibility", "profiles")]
    {
        let column = if table == "posts" { "visibility" } else { "default_visibility" };
        for (from, stored) in audiences.into_iter().enumerate() {
            for (to, asked) in audiences.into_iter().enumerate() {
                for (revision, is_current) in
                    [(json!(5), true), (json!(4), false), (json!(6), false), (Value::Null, false)]
                {
                    let sql = format!("UPDATE {table} SET {column} = '{stored}', privacy_revision = 5");
                    sqlx::raw_sql(sqlx::AssertSqlSafe(sql)).execute(&db).await.unwrap();
                    let body = json!({ field: asked, "privacyRevision": revision });
                    let label = format!("{path} {stored} {body}");
                    let (status, answer) = call(&app, author, "PATCH", &path, Some(body)).await;
                    let accepted = to <= from || is_current;
                    assert_eq!(status, if accepted { OK } else { CONFLICT }, "{label}");
                    let (_, now) = call(&app, author, "GET", &path, None).await;
                    if accepted {
                        assert_eq!(answer, now, "{label}");
                    } else {
                        let named = json!([{ "field": "privacyRevision", "reason": "outdated" }]);
                        assert_eq!(answer["fields"], named, "{label}");
                    }
                    // Raised also when the value stays the same, and never by a refusal.
                    let expected = if accepted { (asked, 6) } else { (stored, 5) };
                    assert_eq!(
                        (&now[field], &now["privacyRevision"]),
                        (&json!(expected.0), &json!(expected.1))
                    );
                    assert_eq!(now["wordsRevision"], 1, "{label}");
                }
            }
        }
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn words_and_audience_are_protected_separately(db: PgPool) {
    let app = app(&db);
    let (author, friend) = friends(&db, "author", "friend").await;
    let post = old_post(&db, author, "FRIENDS", 1).await;
    let path = format!("/posts/{post}");
    let change = |body: Value| call(&app, author, "PATCH", &path, Some(body));

    // The caption arrives first, and then the slow narrowing that was chosen on the same state.
    let (status, now) = change(json!({ "wordsRevision": 1, "caption": "Fixed" })).await;
    assert_eq!((status, &now["wordsRevision"], &now["privacyRevision"]), (OK, &json!(2), &json!(1)));
    let (status, now) = change(json!({ "privacyRevision": 1, "visibility": "ONLY_ME" })).await;
    assert_eq!((status, &now["wordsRevision"], &now["privacyRevision"]), (OK, &json!(2), &json!(2)));
    assert_eq!((&now["caption"], &now["visibility"]), (&json!("Fixed"), &json!("ONLY_ME")));

    // Everything is saved or nothing, and the answer names the part.
    let refused = async |body: Value, parts: &[&str]| {
        let (status, problem) = change(body).await;
        let fields: Vec<_> = parts.iter().map(|p| json!({ "field": p, "reason": "outdated" })).collect();
        assert_eq!((status, &problem["fields"]), (CONFLICT, &json!(fields)));
        assert_eq!(call(&app, author, "GET", &path, None).await.1, now);
    };
    let (words, privacy) = ("wordsRevision", "privacyRevision");
    refused(json!({ words: 1, "caption": "x", privacy: 2, "visibility": "FRIENDS" }), &[words]).await;
    refused(json!({ words: 2, "caption": "x", privacy: 1, "visibility": "FRIENDS" }), &[privacy]).await;
    refused(json!({ words: 1, "caption": "x", "visibility": "FRIENDS" }), &[words, privacy]).await;
    refused(json!({ "caption": "x" }), &[words]).await;
    // A request about nothing changes nothing.
    assert_eq!(change(json!({})).await, (OK, now.clone()));
    for body in [json!({ "revision": 1 }), json!({ words: "2" }), json!({ "visibility": "EVERYONE" })] {
        assert_eq!(change(body).await.0, MALFORMED);
    }

    // Only the author learns the revisions, because they tell of changes. Others learn nothing from asking.
    let (_, now) = change(json!({ words: 2, "caption": "x", privacy: 2, "visibility": "FRIENDS" })).await;
    assert_eq!((&now[words], &now[privacy]), (&json!(3), &json!(3)));
    let (_, seen) = call(&app, friend, "GET", &path, None).await;
    assert_eq!((&seen["caption"], &seen[words], &seen[privacy]), (&json!("x"), &Value::Null, &Value::Null));
    for body in [json!({ words: 1, "caption": "y" }), json!({ "visibility": "ONLY_ME" })] {
        assert_eq!(call(&app, friend, "PATCH", &path, Some(body)).await.0, StatusCode::FORBIDDEN);
    }
}

/// Otherwise the wider audience stays when the app stops before it sends the rest alone.
#[sqlx::test(migrations = "./migrations")]
async fn a_refusal_still_saves_what_makes_something_narrower(db: PgPool) {
    let app = app(&db);
    let author = person(&db, "author").await;
    let post = old_post(&db, author, "FRIENDS", 1).await;
    let path = format!("/posts/{post}");
    let refused = async |path: &str, body: Value, parts: &[&str]| {
        let (status, problem) = call(&app, author, "PATCH", path, Some(body)).await;
        let fields: Vec<_> = parts.iter().map(|p| json!({ "field": p, "reason": "outdated" })).collect();
        assert_eq!((status, &problem["fields"]), (CONFLICT, &json!(fields)));
        call(&app, author, "GET", path, None).await.1
    };
    let (words, privacy) = ("wordsRevision", "privacyRevision");
    // Complete as the installed app sends it.
    let body = json!({ words: 7, "caption": "x", privacy: 1, "visibility": "CLOSE_FRIENDS" });
    let mut expected = call(&app, author, "GET", &path, None).await.1;
    expected["visibility"] = "CLOSE_FRIENDS".into();
    expected[privacy] = 2.into();
    assert_eq!(refused(&path, body.clone(), &[words]).await, expected);
    // The same once more keeps the value, but it is a choice too: a wider one that was made before it, on the
    // state of now, is refused from then on.
    expected[privacy] = 3.into();
    assert_eq!(refused(&path, body, &[words]).await, expected);
    assert_eq!(refused(&path, json!({ privacy: 2, "visibility": "FRIENDS" }), &[privacy]).await, expected);

    let sql = "UPDATE profiles SET default_visibility = 'CLOSE_FRIENDS', searchable = true";
    let mut expected = call(&app, author, "GET", "/me", None).await.1;
    for (body, parts, search, default) in [
        (json!({ words: 7, "bio": "x", "searchable": false }), vec![words], false, "CLOSE_FRIENDS"),
        (json!({ words: 7, "bio": "x", "defaultVisibility": "ONLY_ME" }), vec![words], true, "ONLY_ME"),
        // Each value counts alone: the wider one next to it is not saved.
        (
            json!({ "searchable": false, "defaultVisibility": "FRIENDS" }),
            vec![privacy],
            false,
            "CLOSE_FRIENDS",
        ),
        (
            json!({ words: 7, "bio": "x", "searchable": false, "defaultVisibility": "FRIENDS" }),
            vec![words, privacy],
            false,
            "CLOSE_FRIENDS",
        ),
        // The value that is stored already is a choice too.
        (
            json!({ words: 7, "bio": "x", "defaultVisibility": "CLOSE_FRIENDS" }),
            vec![words],
            true,
            "CLOSE_FRIENDS",
        ),
        (json!({ words: 7, "bio": "x", "searchable": true }), vec![words], true, "CLOSE_FRIENDS"),
    ] {
        sqlx::raw_sql(sql).execute(&db).await.unwrap();
        expected[privacy] = (expected[privacy].as_i64().unwrap() + 1).into();
        expected["searchable"] = search.into();
        expected["defaultVisibility"] = default.into();
        assert_eq!(refused("/me", body, &parts).await, expected);
    }
}

/// Sends all requests at once and gives the number of accepted ones.
async fn at_once(app: &Router, who: Uuid, path: &str, bodies: Vec<Value>) -> i64 {
    let sent = bodies.into_iter().map(|body| {
        let (app, path) = (app.clone(), path.to_owned());
        tokio::spawn(async move { call(&app, who, "PATCH", &path, Some(body)).await.0 })
    });
    let mut accepted = 0;
    for status in sent.collect::<Vec<_>>() {
        let status = status.await.unwrap();
        assert!([OK, CONFLICT].contains(&status), "{status}");
        accepted += i64::from(status == OK);
    }
    accepted
}

#[sqlx::test(migrations = "./migrations")]
async fn changes_at_the_same_time_are_all_counted_and_the_narrowest_wins(db: PgPool) {
    let app = app(&db);
    let author = person(&db, "author").await;
    let post = old_post(&db, author, "CLOSE_FRIENDS", 1).await;
    for (path, words, audience) in
        [(format!("/posts/{post}"), "caption", "visibility"), ("/me".into(), "bio", "defaultVisibility")]
    {
        let many = |body: &dyn Fn(i32) -> Value| (0..8).map(body).collect::<Vec<_>>();
        let texts = many(&|n| json!({ "wordsRevision": 1, words: format!("words {n}") }));
        assert_eq!(at_once(&app, author, &path, texts).await, 1, "{path}");
        for round in 0..5 {
            let (_, now) = call(&app, author, "GET", &path, None).await;
            let mixed = many(&|n| {
                let to = if n % 2 == 0 { "FRIENDS" } else { "ONLY_ME" };
                json!({ "privacyRevision": now["privacyRevision"], audience: to })
            });
            let accepted = at_once(&app, author, &path, mixed).await;
            let (_, after) = call(&app, author, "GET", &path, None).await;
            assert_eq!(after[audience], "ONLY_ME", "{path} {round}");
            let raised =
                after["privacyRevision"].as_i64().unwrap() - now["privacyRevision"].as_i64().unwrap();
            assert_eq!(raised, accepted, "{path} {round}");
            assert_eq!(after["wordsRevision"], 2);
        }
    }
}
