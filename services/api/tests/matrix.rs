//! The access matrix (R31): every method and path, asked by every kind of person. Expected results come from
//! `specs/phase-1-design.md` and `docs/SECURITY_MODEL.md`, not from the handlers.
//! Needs the services in `compose.test.yml`. Each test gets its own empty database.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;
#[path = "matrix/groups.rs"]
mod groups;

use std::{cell::RefCell, collections::BTreeSet, path::Path};

use axum::{
    Router,
    body::{Body, to_bytes},
    http::Request,
};
use common::*;
use fitness_api::jobs::Worker;
use fitness_domain::social::TERMS_VERSION;
use image::{ExtendedColorType, ImageEncoder, codecs::jpeg::JpegEncoder};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

/// The nine viewers of the security model, two more states of a request, and two people without access.
/// `Author` owns the target of a request: the profile, post, comment, picture or code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Who {
    Author,
    Close,
    Friend,
    /// Asked the author, who has not answered.
    Pending,
    /// Asked the author, who declined.
    Declined,
    /// Was asked by the author.
    Received,
    Former,
    Stranger,
    /// The author blocked them.
    Blocked,
    /// They blocked the author.
    Blocker,
    SignedOut,
    NoProfile,
    /// A close friend of the author who asked for their own account to be deleted.
    Deleting,
}

use Who::*;

const EVERYONE: [Who; 13] = [
    Author, Close, Friend, Pending, Declined, Received, Former, Stranger, Blocked, Blocker, SignedOut,
    NoProfile, Deleting,
];

impl Who {
    fn is_member(self) -> bool {
        !matches!(self, SignedOut | NoProfile | Deleting)
    }

    fn may_see(self, visibility: &str) -> bool {
        match visibility {
            "FRIENDS" => matches!(self, Author | Close | Friend),
            "CLOSE_FRIENDS" => matches!(self, Author | Close),
            _ => self == Author,
        }
    }
}

const VISIBILITIES: [&str; 4] = ["ONLY_ME", "FRIENDS", "CLOSE_FRIENDS", "SELECTED_GROUP"];

/// What a request is about. A second one with made-up values stands for things that do not exist.
#[derive(Debug, Clone)]
struct Target {
    person: Uuid,
    name: String,
    post: Uuid,
    media: Uuid,
    /// A checked picture that no post uses.
    unused: Uuid,
    comment: Uuid,
    code: String,
}

impl Target {
    fn missing() -> Self {
        Self {
            person: Uuid::new_v4(),
            name: "nobody_here".into(),
            post: Uuid::new_v4(),
            media: Uuid::new_v4(),
            unused: Uuid::new_v4(),
            comment: Uuid::new_v4(),
            code: "ZZZZZ99999".into(),
        }
    }
}

type MakeBody = fn(&World, &Target) -> Value;

/// One word for each person. A number is a status. `with` and `without` are 200, and say whether the target is
/// in the answer. Anything else is 200 with that relationship.
enum Expect {
    /// In the order of [`EVERYONE`].
    Each(&'static str),
    /// Depends on the audience of the post. Someone in a block with the author has a word of their own.
    Post { author: &'static str, seen: &'static str, unseen: &'static str, blocked: &'static str },
}

struct Entry {
    method: &'static str,
    path: &'static str,
    body: MakeBody,
    expect: Expect,
}

fn nothing(_: &World, _: &Target) -> Value {
    Value::Null
}

const fn each(method: &'static str, path: &'static str, body: MakeBody, words: &'static str) -> Entry {
    Entry { method, path, body, expect: Expect::Each(words) }
}

/// A route that answers 404 to everyone who may not see the post.
const fn post(
    method: &'static str,
    path: &'static str,
    body: MakeBody,
    author: &'static str,
    seen: &'static str,
) -> Entry {
    Entry { method, path, body, expect: Expect::Post { author, seen, unseen: "404", blocked: "404" } }
}

const fn posts(path: &'static str, blocked: &'static str) -> Entry {
    let expect = Expect::Post { author: "with", seen: "with", unseen: "without", blocked };
    Entry { method: "GET", path, body: nothing, expect }
}

const OWN_200: &str = "200 200 200 200 200 200 200 200 200 200 401 401 401";
const OWN_201: &str = "201 201 201 201 201 201 201 201 201 201 401 401 401";
const OWN_204: &str = "204 204 204 204 204 204 204 204 204 204 401 401 401";

const OWN_404: &str = "404 404 404 404 404 404 404 404 404 404 401 401 401";
const OWN_503: &str = "503 503 503 503 503 503 503 503 503 503 401 401 401";

/// A valid request for a review or a plan.
fn coach(is_review: bool) -> Value {
    let profile = json!({ "heightCm": 170, "weightG": 65_000, "goal": "FITNESS", "level": "BEGINNER",
        "equipment": "GYM", "minutes": 45, "weekdays": [1, 4] });
    if !is_review {
        return json!({ "service": "Google", "language": "EN", "profile": profile });
    }
    let push_up = json!({ "exercise": "push-up", "muscleGroup": "CHEST", "targetSets": 3, "targetReps": 10,
        "restSeconds": 60, "sets": [{ "reps": 10, "weightG": null }], "lastSets": [] });
    json!({ "service": "Google", "language": "EN", "profile": profile, "minutes": 30, "exercises": [push_up],
        "planned": 2, "done": 1 })
}

/// The ID that a caller chooses for something new.
const NEW: Uuid = Uuid::from_u128(0x99);

/// Every method and path of the API once, except the ones below a group, which are in `matrix/groups.rs`.
#[rustfmt::skip]
const ENTRIES: &[Entry] = &[
    // Columns:                        author close friend pending declined received former stranger blocked blocker | signed out, no profile, deleting
    each("GET", "/health", nothing, "200 200 200 200 200 200 200 200 200 200 200 200 200"),
    each("GET", "/pages/delete-account", nothing, "200 200 200 200 200 200 200 200 200 200 200 200 200"),
    // A draft until a lawyer has read it.
    each("GET", "/pages/privacy", nothing, "404 404 404 404 404 404 404 404 404 404 404 404 404"),
    each("GET", "/pages/admin", nothing, "200 200 200 200 200 200 200 200 200 200 200 200 200"),
    each("GET", "/pages/admin/app.js", nothing, "200 200 200 200 200 200 200 200 200 200 200 200 200"),
    each("GET", "/pages/admin/app.css", nothing, "200 200 200 200 200 200 200 200 200 200 200 200 200"),
    each("GET", "/me/export?part=COMMENTS", nothing, OWN_200),
    each("GET", "/me", nothing, "200 200 200 200 200 200 200 200 200 200 401 404 409"),
    each("POST", "/me", |w, _| json!({ "username": w.name, "displayName": w.name, "adultConfirmed": true, "termsVersion": TERMS_VERSION }),
        "200 200 200 200 200 200 200 200 200 200 401 200 409"),
    each("PATCH", "/me", |_, _| json!({ "wordsRevision": 1, "bio": "Another invented bio" }), OWN_200),
    each("PUT", "/me/avatar", |w, _| json!({ "mediaId": w.own_picture }), OWN_200),
    each("DELETE", "/me/avatar", nothing, OWN_200),
    each("DELETE", "/me/content", nothing, OWN_204),
    each("POST", "/me/deletion", nothing, "204 204 204 204 204 204 204 204 204 204 401 204 204"),
    each("GET", "/users?query={name}", nothing, "without with with with with with with with without without 401 401 401"),
    each("GET", "/users/{person}", nothing, "MYSELF FRIEND FRIEND REQUEST_SENT REQUEST_SENT REQUEST_RECEIVED NONE NONE 404 404 401 401 401"),
    each("GET", "/users/{person}/avatar", nothing, "200 200 200 200 200 200 200 200 404 404 401 401 401"),
    posts("/users/{person}/posts", "404"),
    each("GET", "/people?filter=FRIENDS", nothing, "without with with without without without without without without without 401 401 401"),
    each("POST", "/friend-requests/{person}", nothing, "404 FRIEND FRIEND REQUEST_SENT REQUEST_SENT FRIEND REQUEST_SENT REQUEST_SENT 404 404 401 401 401"),
    each("DELETE", "/friend-requests/{person}", nothing, "404 FRIEND FRIEND NONE NONE REQUEST_RECEIVED NONE NONE 404 404 401 401 401"),
    each("POST", "/friend-requests/{person}/accept", nothing, "404 FRIEND FRIEND 404 404 FRIEND 404 404 404 404 401 401 401"),
    each("POST", "/friend-requests/{person}/decline", nothing, "404 FRIEND FRIEND 404 404 NONE 404 404 404 404 401 401 401"),
    each("DELETE", "/friends/{person}", nothing, "404 NONE NONE REQUEST_SENT REQUEST_SENT REQUEST_RECEIVED NONE NONE 404 404 401 401 401"),
    each("PUT", "/close-friends/{person}", nothing, "404 FRIEND FRIEND 404 404 404 404 404 404 404 401 401 401"),
    each("DELETE", "/close-friends/{person}", nothing, "404 FRIEND FRIEND 404 404 404 404 404 404 404 401 401 401"),
    each("PUT", "/blocks/{person}", nothing, "404 BLOCKED BLOCKED BLOCKED BLOCKED BLOCKED BLOCKED BLOCKED 404 BLOCKED 401 401 401"),
    // The answer never depends on the other person (R18).
    each("DELETE", "/blocks/{person}", nothing, "NONE NONE NONE NONE NONE NONE NONE NONE NONE NONE 401 401 401"),
    each("POST", "/invites", nothing, OWN_200),
    each("DELETE", "/invites", nothing, OWN_204),
    each("POST", "/invites/accept", |_, t| json!({ "code": t.code }), "404 FRIEND FRIEND FRIEND FRIEND FRIEND FRIEND FRIEND 404 404 401 401 401"),
    each("POST", "/media/uploads", |_, _| json!({ "id": NEW, "contentType": "image/jpeg", "byteSize": 1000 }), OWN_201),
    each("POST", "/media/{unused}/complete", nothing, "200 404 404 404 404 404 404 404 404 404 401 401 401"),
    each("DELETE", "/media/{unused}", nothing, "204 404 404 404 404 404 404 404 404 404 401 401 401"),
    each("POST", "/posts", |w, _| json!({ "id": NEW, "mediaIds": [w.own_picture] }), OWN_201),
    posts("/feed", "without"),
    each("GET", "/groups", nothing, OWN_200),
    each("POST", "/groups", |_, _| json!({ "id": NEW, "name": "Invented group" }), OWN_201),
    each("GET", "/notifications", nothing, OWN_200),
    each("GET", "/notifications/unread", nothing, OWN_200),
    each("PUT", "/notifications/seen", |_, _| json!({ "untilMs": 1 }), OWN_204),
    each("GET", "/ai", nothing, OWN_200),
    // Nobody here is an administrator, and the AI is off.
    each("POST", "/ai/plan", |_, _| coach(false), OWN_503),
    each("POST", "/ai/review", |_, _| coach(true), OWN_503),
    each("GET", "/admin/ai", nothing, OWN_404),
    each("PUT", "/admin/ai", |_, _| json!({ "isOn": false, "provider": "GOOGLE", "address": "", "model": "", "apiKey": null, "dailyLimit": 5 }), OWN_404),
    each("POST", "/admin/ai/models", |_, _| json!({ "provider": "GOOGLE", "address": "", "apiKey": "invented-key" }), OWN_404),
    each("POST", "/admin/ai/test", nothing, OWN_404),
    post("GET", "/posts/{post}", nothing, "200", "200"),
    post("PATCH", "/posts/{post}", |_, _| json!({ "wordsRevision": 1, "caption": "Another invented caption" }), "200", "403"),
    post("DELETE", "/posts/{post}", nothing, "204", "403"),
    post("PUT", "/posts/{post}/hidden", nothing, "409", "204"),
    post("DELETE", "/posts/{post}/hidden", nothing, "409", "204"),
    post("GET", "/posts/{post}/media/{media}", nothing, "200", "200"),
    post("PUT", "/posts/{post}/reaction", |_, _| json!({ "kind": "CHEER" }), "200", "200"),
    post("DELETE", "/posts/{post}/reaction", nothing, "200", "200"),
    post("GET", "/posts/{post}/comments", nothing, "200", "200"),
    post("POST", "/posts/{post}/comments", |_, _| json!({ "id": NEW, "body": "Invented words" }), "201", "201"),
    // Written by a third person. One's own comments are tested below.
    post("DELETE", "/comments/{comment}", nothing, "204", "403"),
    // About a post. Reports about people and comments are tested below.
    post("POST", "/reports", |_, t| json!({ "targetKind": "POST", "targetId": t.post, "reason": "SPAM", "details": null }), "409", "204"),
];

impl Entry {
    fn word(&self, who: Who, visibility: &str) -> &'static str {
        let index = EVERYONE.iter().position(|w| *w == who).unwrap();
        match self.expect {
            Expect::Each(words) => words.split(' ').nth(index).unwrap(),
            Expect::Post { .. } if !who.is_member() => "401",
            Expect::Post { author, .. } if who == Author => author,
            Expect::Post { blocked, .. } if matches!(who, Blocked | Blocker) => blocked,
            Expect::Post { seen, .. } if who.may_see(visibility) => seen,
            Expect::Post { unseen, .. } => unseen,
        }
    }

    fn visibilities(&self) -> &'static [&'static str] {
        if matches!(self.expect, Expect::Post { .. }) { &VISIBILITIES } else { &["FRIENDS"] }
    }

    fn request(&self, world: &World, target: &Target) -> (String, Value) {
        let path = self
            .path
            .replace("{person}", &target.person.to_string())
            .replace("{name}", &target.name)
            .replace("{post}", &target.post.to_string())
            .replace("{media}", &target.media.to_string())
            .replace("{unused}", &target.unused.to_string())
            .replace("{comment}", &target.comment.to_string());
        (path, (self.body)(world, target))
    }

    fn has_target(&self) -> bool {
        self.path.contains('{') || matches!(self.path, "/invites/accept" | "/reports")
    }

    async fn ask(&self, world: &World, target: &Target) -> Answer {
        let (path, body) = self.request(world, target);
        world.ask(world.viewer, self.method, &path, body).await
    }
}

/// Everything a caller can observe.
#[derive(Debug, Clone, PartialEq)]
struct Answer {
    status: u16,
    headers: Vec<(String, String)>,
    body: Value,
}

impl Answer {
    fn code(&self) -> &str {
        self.body["code"].as_str().unwrap_or_default()
    }

    fn contains(&self, id: Uuid) -> bool {
        self.body.to_string().contains(&id.to_string())
    }

    fn fits(&self, word: &str, target: Uuid) -> bool {
        match word {
            "with" => self.status == 200 && self.contains(target),
            "without" => self.status == 200 && !self.contains(target),
            _ => match word.parse::<u16>() {
                Ok(status) => self.status == status,
                Err(_) => self.status == 200 && relationship(&self.body) == word,
            },
        }
    }

    /// Without what differs between two equal requests: times, signed links and new codes.
    fn plain(mut self) -> Self {
        fn clear(value: &mut Value) {
            match value {
                Value::Array(items) => items.iter_mut().for_each(clear),
                Value::Object(fields) => {
                    // Its ID is made at that moment.
                    let is_notification = fields.contains_key("isNew");
                    for (name, value) in fields {
                        let varies =
                            name.ends_with("AtMs") || name == "url" || (is_notification && name == "id");
                        let is_invite = name == "code" && value.as_str().is_some_and(|c| c.len() == 10);
                        if varies || is_invite { *value = Value::Null } else { clear(value) }
                    }
                }
                _ => {}
            }
        }
        clear(&mut self.body);
        self.headers.retain(|(name, _)| name != "content-length");
        self
    }
}

/// The kind in a `Relationship` or in a `UserProfile`.
fn relationship(body: &Value) -> &str {
    body["kind"].as_str().or_else(|| body["relationship"]["kind"].as_str()).unwrap_or_default()
}

/// Every field name that the contracts allow in an answer. Anything else, such as health or route data, a
/// storage key, an email address or the list a person is on, is a leak.
const FIELDS: &str = "title status code fields field reason \
    id username displayName bio preferredActivities avatarVersion searchable defaultVisibility wordsRevision privacyRevision \
    user relationship kind isCloseFriend items nextCursor expiresAtMs \
    author caption visibility media mediaId width height publishedAtMs reactions count myReaction commentCount \
    body createdAtMs canDelete url expiresInSeconds \
    postId value text \
    name isOwner memberCount owner invitedAtMs groups invites declined members invited challenges events target \
    startDate endDate numbers sharedAtMs creator canChange place note startsAtMs answers answer actor targetId group isNew \
    service used limit isAdmin";

/// Looks for things that no answer to `viewer` may hold.
fn leaks(value: &Value, viewer: Option<Uuid>, found: &mut Vec<String>) {
    match value {
        Value::Array(items) => items.iter().for_each(|item| leaks(item, viewer, found)),
        Value::Object(fields) => {
            for (name, inner) in fields {
                if !FIELDS.split_whitespace().any(|known| known == name) {
                    found.push(format!("unknown field {name}"));
                }
                leaks(inner, viewer, found);
            }
            if fields.contains_key("visibility") {
                let is_author = viewer.is_some_and(|v| fields["author"]["id"] == json!(v));
                let is_for_group = !fields.get("group").unwrap_or(&Value::Null).is_null();
                for name in ["visibility", "wordsRevision", "privacyRevision"] {
                    let value = &fields[name];
                    // The author learns the audience "a group" from what is missing.
                    if name == "visibility" && is_author && is_for_group && value.is_null() {
                        continue;
                    }
                    if value.is_null() == is_author {
                        found.push(format!("{name} is {value}, viewer is the author: {is_author}"));
                    }
                }
            }
        }
        _ => {}
    }
}

/// One author with a post, one viewer, and a third person who wrote a comment. IDs are the same in every world.
struct World {
    app: Router,
    db: PgPool,
    viewer: Option<Uuid>,
    /// The viewer's username.
    name: &'static str,
    /// The viewer's own checked picture, not used yet.
    own_picture: Uuid,
    writer: Uuid,
    target: Target,
    problems: RefCell<Vec<String>>,
}

async fn execute(db: &PgPool, sql: &'static str, ids: &[Uuid]) {
    let mut query = sqlx::query(sql);
    for id in ids {
        query = query.bind(id);
    }
    query.execute(db).await.unwrap();
}

async fn add_person(db: &PgPool, id: Uuid, name: &str) {
    sqlx::query(
        "INSERT INTO profiles (id, username, display_name, bio, preferred_activities, avatar_object_key,
           avatar_version, adult_confirmed_at, terms_version, terms_accepted_at)
         VALUES ($1, $2, $2, 'Invented bio', '{RUNNING}', 'avatars/matrix.jpg', $1::text, now(), $3, now())",
    )
    .bind(id)
    .bind(name)
    .bind(TERMS_VERSION)
    .execute(db)
    .await
    .unwrap();
}

/// A checked picture. Its file is stored only where a test needs it.
async fn add_picture(db: &PgPool, id: Uuid, owner: Uuid) {
    let key = format!("matrix/{}", Uuid::new_v4());
    sqlx::query(
        "INSERT INTO post_media (id, owner_id, object_key, status, content_type, byte_size, width, height)
         VALUES ($1, $2, $3, 'READY', 'image/jpeg', 10, 40, 20)",
    )
    .bind(id)
    .bind(owner)
    .bind(key)
    .execute(db)
    .await
    .unwrap();
}

/// With the audience `SELECTED_GROUP`, `group` says which.
async fn add_post(db: &PgPool, id: Uuid, media: Uuid, author: Uuid, visibility: &str, group: Option<Uuid>) {
    sqlx::query(
        "INSERT INTO posts (id, author_id, visibility, caption, published_at, group_id)
         VALUES ($1, $2, $3, 'Invented caption', '2026-12-01T08:00:00Z', $4)",
    )
    .bind(id)
    .bind(author)
    .bind(visibility)
    .bind(group)
    .execute(db)
    .await
    .unwrap();
    add_picture(db, media, author).await;
    execute(db, "UPDATE post_media SET post_id = $1 WHERE id = $2", &[id, media]).await;
}

async fn add_comment(db: &PgPool, id: Uuid, post: Uuid, writer: Uuid) {
    execute(
        db,
        "INSERT INTO comments (id, post_id, author_id, body) VALUES ($1, $2, $3, 'Invented words')",
        &[id, post, writer],
    )
    .await;
}

async fn befriend(db: &PgPool, one: Uuid, other: Uuid) {
    relate(db, one, other, "ACCEPTED").await;
    execute(
        db,
        "UPDATE friendships SET responded_at = now() WHERE user_low = LEAST($1, $2) AND user_high = GREATEST($1, $2)",
        &[one, other],
    )
    .await;
}

async fn make_close(db: &PgPool, owner: Uuid, member: Uuid) {
    execute(db, "INSERT INTO close_friends (owner_id, member_id) VALUES ($1, $2)", &[owner, member]).await;
}

async fn ask_deletion(db: &PgPool, person: Uuid) {
    execute(db, "UPDATE profiles SET deletion_requested_at = now() WHERE id = $1", &[person]).await;
}

impl World {
    /// Empties the database and builds the world again. `turned` swaps the order of the two people's IDs,
    /// because a friendship is stored by that order.
    async fn new(db: &PgPool, who: Who, visibility: &str, turned: bool) -> Self {
        execute(db, "DELETE FROM profiles", &[]).await;
        execute(db, "DELETE FROM jobs", &[]).await;
        execute(db, "DELETE FROM content_reports", &[]).await;
        let id = Uuid::from_u128;
        let (author, other) = if turned { (id(0xb0), id(0xa0)) } else { (id(0xa0), id(0xb0)) };
        let writer = id(0xc0);
        let (viewer, name) = match who {
            Author => (Some(author), "the_author"),
            SignedOut => (None, "the_viewer"),
            _ => (Some(other), "the_viewer"),
        };
        let mut world = Self {
            app: app(db),
            db: db.clone(),
            viewer,
            name,
            own_picture: id(0xd3),
            writer,
            target: Target {
                person: author,
                name: "the_author".into(),
                post: id(0xe0),
                media: id(0xd1),
                unused: id(0xd2),
                comment: id(0xf0),
                code: String::new(),
            },
            problems: RefCell::default(),
        };
        add_person(db, author, "the_author").await;
        add_person(db, writer, "the_writer").await;
        befriend(db, writer, author).await;
        // A group that nobody else is in.
        let group = (visibility == "SELECTED_GROUP").then_some(id(0x90));
        if let Some(group) = group {
            groups::add_group(db, group, author).await;
        }
        add_post(db, world.target.post, world.target.media, author, visibility, group).await;
        add_comment(db, world.target.comment, world.target.post, writer).await;
        execute(
            db,
            "INSERT INTO reactions (post_id, user_id, kind) VALUES ($1, $2, 'FIRE')",
            &[world.target.post, writer],
        )
        .await;
        add_picture(db, world.target.unused, author).await;
        if !matches!(who, Author | SignedOut | NoProfile) {
            add_person(db, other, "the_viewer").await;
        }
        if !matches!(who, SignedOut | NoProfile) {
            add_picture(db, world.own_picture, viewer.unwrap()).await;
        }
        world.connect(who, author, other).await;
        let invite = world.ask(Some(author), "POST", "/invites", Value::Null).await;
        world.target.code = invite.code().to_owned();
        assert_eq!(world.target.code.len(), 10, "{invite:?}");
        world
    }

    /// Former friends and blocked people get there through the API, so nothing is left over that could not be.
    async fn connect(&self, who: Who, author: Uuid, other: Uuid) {
        let db = &self.db;
        match who {
            Author | Stranger | SignedOut | NoProfile => {}
            Pending => relate(db, other, author, "PENDING").await,
            Declined => {
                relate(db, other, author, "DECLINED").await;
                execute(db, "UPDATE friendships SET responded_at = now() WHERE requested_by = $1", &[other])
                    .await;
            }
            Received => relate(db, author, other, "PENDING").await,
            Friend | Close | Former | Blocked | Blocker | Deleting => befriend(db, other, author).await,
        }
        if matches!(who, Close | Former | Blocked | Blocker | Deleting) {
            make_close(db, author, other).await;
        }
        let (person, method, path) = match who {
            Former => (author, "DELETE", format!("/friends/{other}")),
            Blocked => (author, "PUT", format!("/blocks/{other}")),
            Blocker => (other, "PUT", format!("/blocks/{author}")),
            Deleting => return ask_deletion(db, other).await,
            _ => return,
        };
        let answer = self.ask(Some(person), method, &path, Value::Null).await;
        assert_eq!(answer.status, 200, "{method} {path} {answer:?}");
    }

    async fn ask(&self, who: Option<Uuid>, method: &str, path: &str, body: Value) -> Answer {
        let uri = if path == "/health" { path.to_owned() } else { format!("/api/v1{path}") };
        let mut request =
            Request::builder().method(method).uri(uri).header("content-type", "application/json");
        if let Some(person) = who {
            request = request.header("authorization", format!("Bearer {}", token(person)));
        }
        let content = if body.is_null() { Body::empty() } else { Body::from(body.to_string()) };
        let response = self.app.clone().oneshot(request.body(content).unwrap()).await.unwrap();
        let status = response.status().as_u16();
        let mut headers: Vec<_> = response
            .headers()
            .iter()
            .map(|(name, value)| (name.to_string(), value.to_str().unwrap().to_owned()))
            .collect();
        headers.sort();
        let bytes = to_bytes(response.into_body(), 1 << 20).await.unwrap();
        let body = serde_json::from_slice(&bytes).unwrap_or_else(|_| {
            if bytes.is_empty() { Value::Null } else { json!(String::from_utf8_lossy(&bytes)) }
        });
        let mut found = Vec::new();
        leaks(&body, who, &mut found);
        for leak in found {
            self.problem(format!("{method} {path}: {leak} in {body}"));
        }
        Answer { status, headers, body }
    }

    async fn get(&self, who: Uuid, path: &str) -> Answer {
        self.ask(Some(who), "GET", path, Value::Null).await
    }

    fn problem(&self, text: String) {
        self.problems.borrow_mut().push(text);
    }

    fn check(&self, right: bool, text: impl FnOnce() -> String) {
        if !right {
            self.problem(text());
        }
    }

    /// A checksum of every table, to prove that a refused request changed nothing.
    async fn state(&self) -> Vec<String> {
        sqlx::query_scalar(
            "SELECT md5(coalesce(string_agg(line, '|' ORDER BY line), '')) FROM (
               SELECT 1 AS n, t::text AS line FROM profiles t UNION ALL
               SELECT 2, t::text FROM friendships t UNION ALL
               SELECT 3, t::text FROM close_friends t UNION ALL
               SELECT 4, t::text FROM blocked_users t UNION ALL
               SELECT 5, t::text FROM posts t UNION ALL
               SELECT 6, t::text FROM post_media t UNION ALL
               SELECT 7, t::text FROM comments t UNION ALL
               SELECT 8, t::text FROM reactions t UNION ALL
               SELECT 9, t::text FROM hidden_posts t UNION ALL
               SELECT 10, t::text FROM content_reports t UNION ALL
               SELECT 11, t::text FROM jobs t UNION ALL
               SELECT 12, t::text FROM friend_invites t UNION ALL
               SELECT 13, t::text FROM groups t UNION ALL
               SELECT 14, t::text FROM group_members t UNION ALL
               SELECT 15, t::text FROM challenges t UNION ALL
               SELECT 16, t::text FROM challenge_numbers t UNION ALL
               SELECT 17, t::text FROM group_events t UNION ALL
               SELECT 18, t::text FROM event_answers t UNION ALL
               SELECT 19, t::text FROM notifications t) all_rows
             GROUP BY n ORDER BY n",
        )
        .fetch_all(&self.db)
        .await
        .unwrap()
    }

    /// Stores the file of the viewer's own picture, for the route that reads it.
    async fn store_own_picture(&self) -> String {
        let mut jpeg = Vec::new();
        JpegEncoder::new(&mut jpeg).write_image(&[90; 40 * 20 * 3], 40, 20, ExtendedColorType::Rgb8).unwrap();
        let key: String = sqlx::query_scalar("SELECT object_key FROM post_media WHERE id = $1")
            .bind(self.own_picture)
            .fetch_one(&self.db)
            .await
            .unwrap();
        store().put(&key, "image/jpeg", jpeg).await.unwrap();
        key
    }
}

/// Shows all problems of a test together.
fn finish(problems: Vec<String>) {
    assert!(problems.is_empty(), "{} problems:\n{}", problems.len(), problems.join("\n"));
}

// Routes

/// Reads `.route("/path", get(a).post(b))` from the sources. Parameter names do not matter.
fn routes_in(source: &str) -> Vec<(String, String)> {
    let mut found = Vec::new();
    for part in source.split(".route(").skip(1) {
        let mut pieces = part.trim_start().strip_prefix('"').expect("a literal path").splitn(2, '"');
        let (path, rest) = (pieces.next().unwrap(), pieces.next().unwrap());
        let mut depth = 1;
        let end = rest.find(|c| {
            depth += i32::from(c == '(') - i32::from(c == ')');
            depth == 0
        });
        let handlers = &rest[..end.unwrap()];
        let before = found.len();
        for method in ["get", "post", "put", "patch", "delete"] {
            let call = format!("{method}(");
            let is_call = |at: usize| !handlers[..at].ends_with(|c: char| c.is_alphanumeric() || c == '_');
            if handlers.match_indices(&call).any(|(at, _)| is_call(at)) {
                found.push((method.to_uppercase(), anonymous(path)));
            }
        }
        assert!(found.len() > before, "no known method for {path}");
    }
    found
}

/// `/users/{id}/posts?limit=1` becomes `/users/{}/posts`.
fn anonymous(path: &str) -> String {
    let parts = path.split('?').next().unwrap().split('/');
    parts.map(|p| if p.starts_with('{') { "{}" } else { p }).collect::<Vec<_>>().join("/")
}

/// Also those in folders.
fn sources(folder: &Path) -> Vec<std::path::PathBuf> {
    let paths = std::fs::read_dir(folder).unwrap().map(|entry| entry.unwrap().path());
    paths.flat_map(|path| if path.is_dir() { sources(&path) } else { vec![path] }).collect()
}

#[test]
fn every_route_has_one_entry() {
    let mut routes = Vec::new();
    for file in sources(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src")) {
        let source = std::fs::read_to_string(file).unwrap();
        for other in [".route_service(", ".nest_service(", ".fallback_service("] {
            assert!(!source.contains(other), "the matrix cannot see routes added with {other}");
        }
        routes.extend(routes_in(&source));
    }
    let mut listed: Vec<_> = ENTRIES.iter().map(|e| (e.method.to_owned(), anonymous(e.path))).collect();
    listed.extend(groups::new_routes());
    let (routes_set, listed_set): (BTreeSet<_>, BTreeSet<_>) =
        (routes.iter().cloned().collect(), listed.iter().cloned().collect());
    assert_eq!(listed_set.len(), listed.len(), "an entry is there twice");
    let (missing, unknown): (Vec<_>, Vec<_>) =
        (routes_set.difference(&listed_set).collect(), listed_set.difference(&routes_set).collect());
    assert!(missing.is_empty(), "routes without an entry: {missing:?}");
    assert!(unknown.is_empty(), "entries without a route: {unknown:?}");
}

/// The checks above and below are only worth something if they notice a mistake.
#[test]
fn the_checks_find_mistakes() {
    let source = r#"x.route("/a/{id}", get(read).delete(delete_it)).route(
        "/b", put(target_get))"#;
    let found = [("GET", "/a/{}"), ("DELETE", "/a/{}"), ("PUT", "/b")];
    assert_eq!(routes_in(source), found.map(|(method, path)| (method.to_owned(), path.to_owned())));

    let (author, reader) = (Uuid::from_u128(1), Uuid::from_u128(2));
    let count = |body: &Value, viewer: Uuid| {
        let mut found = Vec::new();
        leaks(body, Some(viewer), &mut found);
        found.len()
    };
    let post = |visibility: Value, revision: Value| json!({ "items": [{ "author": { "id": author }, "visibility": visibility, "wordsRevision": revision, "privacyRevision": revision }] });
    let shown = post(json!("CLOSE_FRIENDS"), json!(2));
    let hidden = post(Value::Null, Value::Null);
    assert_eq!([count(&shown, author), count(&shown, reader)], [0, 3]);
    assert_eq!([count(&hidden, author), count(&hidden, reader)], [3, 0]);
    assert_eq!(count(&post(Value::Null, json!(2)), reader), 2);
    assert_eq!(count(&json!({ "user": { "heartRate": 1, "route": [] } }), reader), 2);
}

/// Asks the running router too, in case a route is added in a way that the source text does not show.
#[sqlx::test(migrations = "./migrations")]
async fn paths_accept_only_listed_methods(db: PgPool) {
    let mut world = World::new(&db, Stranger, "FRIENDS", false).await;
    let missing = Target::missing();
    for entry in ENTRIES {
        for method in ["GET", "POST", "PUT", "PATCH", "DELETE"] {
            let listed =
                ENTRIES.iter().any(|e| e.method == method && anonymous(e.path) == anonymous(entry.path));
            let (path, _) = entry.request(&world, &missing);
            // Without a token nothing is changed. A fresh app has a fresh limit.
            world.app = app(&db);
            let status = world.ask(None, method, &path, Value::Null).await.status;
            assert_eq!(status != 405, listed, "{method} {path} gave {status}");
        }
    }
}

// Every route for every viewer

async fn walk(db: &PgPool, who: Who) {
    let mut problems = Vec::new();
    for (number, entry) in ENTRIES.iter().enumerate() {
        for visibility in entry.visibilities() {
            let world = World::new(db, who, visibility, number % 2 == 1).await;
            check_entry(&world, entry, who, visibility).await;
            problems.append(&mut world.problems.borrow_mut());
        }
    }
    finish(problems);
}

async fn check_entry(world: &World, entry: &Entry, who: Who, visibility: &str) {
    let label = format!("{who:?} {} {} ({visibility})", entry.method, entry.path);
    let needs_file = entry.path == "/me/avatar" && entry.method == "PUT" && who.is_member();
    let file = if needs_file { Some(world.store_own_picture().await) } else { None };
    let missing = if entry.has_target() { Some(entry.ask(world, &Target::missing()).await) } else { None };
    let before = world.state().await;
    let answer = entry.ask(world, &world.target).await;
    if let Some(key) = file {
        store().delete(&key).await.unwrap();
    }

    let word = entry.word(who, visibility);
    let target = if matches!(entry.expect, Expect::Post { .. }) && matches!(word, "with" | "without") {
        world.target.post
    } else {
        world.target.person
    };
    world.check(answer.fits(word, target), || format!("{label}: expected {word}, got {answer:?}"));
    if answer.status >= 400 {
        let unchanged = before == world.state().await;
        world.check(unchanged, || format!("{label}: refused with {}, but data changed", answer.status));
        let code = match answer.status {
            401 => "UNAUTHENTICATED",
            403 | 404 => "NOT_FOUND",
            503 => "CAPABILITY_UNAVAILABLE",
            _ => "CONFLICT",
        };
        world.check(answer.code() == code, || format!("{label}: expected code {code}, got {answer:?}"));
    }
    if let Some(missing) = missing {
        check_missing(world, entry, who, word, &answer, &missing, &label);
    }
}

/// A denied item and an item that does not exist must give the same answer, down to the headers.
fn check_missing(
    world: &World,
    entry: &Entry,
    who: Who,
    word: &str,
    answer: &Answer,
    missing: &Answer,
    label: &str,
) {
    let expected = match (entry.method, entry.path) {
        _ if !who.is_member() => 401,
        ("GET", "/users?query={name}") | ("DELETE", "/blocks/{person}") => 200,
        _ => 404,
    };
    world.check(missing.status == expected, || format!("{label}: a missing item gave {missing:?}"));
    let is_search = entry.path.starts_with("/users?");
    if matches!(word, "401" | "404") || (is_search && word == "without") {
        world.check(answer == missing, || {
            format!("{label}: denied and missing differ\n  denied:  {answer:?}\n  missing: {missing:?}")
        });
    }
}

macro_rules! viewers {
    ($($name:ident: $who:ident),+ $(,)?) => { $(
        #[sqlx::test(migrations = "./migrations")]
        async fn $name(db: PgPool) {
            walk(&db, $who).await;
        }
    )+ };
}

viewers!(
    as_author: Author,
    as_close_friend: Close,
    as_friend: Friend,
    as_pending_friend: Pending,
    as_declined_person: Declined,
    as_asked_person: Received,
    as_former_friend: Former,
    as_stranger: Stranger,
    as_blocked_by_the_author: Blocked,
    as_blocker_of_the_author: Blocker,
    as_signed_out: SignedOut,
    as_person_without_profile: NoProfile,
    as_person_being_deleted: Deleting,
);

// Deleted things

/// How a post or its author disappears.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Gone {
    PostDeleted,
    ContentDeleted,
    Removed,
    AuthorLeaves,
}

impl World {
    async fn lose(&self, gone: Gone) {
        let author = Some(self.target.person);
        let (method, path) = match gone {
            Gone::PostDeleted => ("DELETE", format!("/posts/{}", self.target.post)),
            Gone::ContentDeleted => ("DELETE", "/me/content".to_owned()),
            Gone::AuthorLeaves => ("POST", "/me/deletion".to_owned()),
            Gone::Removed => {
                let sql = "UPDATE posts SET removed_by_moderation_at = now() WHERE id = $1";
                return execute(&self.db, sql, &[self.target.post]).await;
            }
        };
        let answer = self.ask(author, method, &path, Value::Null).await;
        assert_eq!(answer.status, 204, "{gone:?} {answer:?}");
    }
}

/// Closest first: whoever could see most before must see nothing now.
#[sqlx::test(migrations = "./migrations")]
async fn deleted_things_look_missing(db: PgPool) {
    let mut problems = Vec::new();
    for gone in [Gone::PostDeleted, Gone::ContentDeleted, Gone::Removed, Gone::AuthorLeaves] {
        for who in EVERYONE.into_iter().filter(|w| w.is_member()) {
            if gone == Gone::AuthorLeaves && who == Author {
                continue;
            }
            for entry in ENTRIES
                .iter()
                .filter(|e| e.has_target() || e.path == "/feed" || e.path.starts_with("/people"))
            {
                let is_post = matches!(entry.expect, Expect::Post { .. });
                if !is_post && gone != Gone::AuthorLeaves {
                    continue;
                }
                let world = World::new(&db, who, "FRIENDS", false).await;
                world.lose(gone).await;
                check_gone(&world, entry, who, gone).await;
                problems.append(&mut world.problems.borrow_mut());
            }
        }
    }
    finish(problems);
}

async fn check_gone(world: &World, entry: &Entry, who: Who, gone: Gone) {
    let label = format!("{gone:?}: {who:?} {} {}", entry.method, entry.path);
    let missing = entry.ask(world, &Target::missing()).await;
    let answer = entry.ask(world, &world.target).await;
    let person_stays = gone != Gone::AuthorLeaves && !matches!(who, Blocked | Blocker);
    if person_stays && entry.path == "/users/{person}/posts" {
        let is_empty = answer.fits("without", world.target.post);
        return world.check(is_empty, || format!("{label}: {answer:?}"));
    }
    // R18: someone who has blocked the person already is told so, whatever became of that person.
    if who == Blocker && (entry.method, entry.path) == ("PUT", "/blocks/{person}") {
        return world.check(answer.fits("BLOCKED", world.target.person), || format!("{label}: {answer:?}"));
    }
    let shown = answer.contains(world.target.post) || answer.contains(world.target.person);
    world.check(!shown, || format!("{label}: still shown in {answer:?}"));
    world.check(answer == missing, || {
        format!("{label}: gone and missing differ\n  gone:    {answer:?}\n  missing: {missing:?}")
    });
}

// Things a person must not find out by comparing

/// Everything a person can read, from every list.
async fn view(world: &World, who: Uuid) -> Vec<(String, Answer)> {
    let mut seen = Vec::new();
    for entry in ENTRIES.iter().filter(|e| e.method == "GET") {
        let path = entry.request(world, &world.target).0;
        let answer = world.get(who, &path).await.plain();
        seen.push((path, answer));
    }
    for filter in ["CLOSE_FRIENDS", "RECEIVED", "SENT", "BLOCKED"] {
        let path = format!("/people?filter={filter}");
        let answer = world.get(who, &path).await.plain();
        seen.push((path, answer));
    }
    seen
}

/// Sends each request in two worlds that differ only in something private, then reads everything. The person
/// who asks must not notice a difference.
async fn compare(db: &PgPool, one: (Who, &str), other: (Who, &str)) {
    let mut problems = Vec::new();
    for entry in ENTRIES {
        let mut results = Vec::new();
        for (who, visibility) in [one, other] {
            let world = World::new(db, who, visibility, false).await;
            let file = if entry.path == "/me/avatar" { Some(world.store_own_picture().await) } else { None };
            let answer = entry.ask(&world, &world.target).await.plain();
            let mut seen = vec![("the answer".to_owned(), answer)];
            seen.extend(view(&world, world.viewer.unwrap()).await);
            if let Some(key) = file {
                store().delete(&key).await.unwrap();
            }
            problems.append(&mut world.problems.borrow_mut());
            results.push(seen);
        }
        for ((place, first), (_, second)) in results[0].iter().zip(&results[1]) {
            if first != second {
                problems.push(format!(
                    "{} {}, then {place}:\n  {one:?}: {first:?}\n  {other:?}: {second:?}",
                    entry.method, entry.path
                ));
            }
        }
    }
    finish(problems);
}

#[sqlx::test(migrations = "./migrations")]
async fn a_close_friend_cannot_tell(db: PgPool) {
    compare(&db, (Close, "FRIENDS"), (Friend, "FRIENDS")).await;
}

#[sqlx::test(migrations = "./migrations")]
async fn a_close_friend_cannot_tell_from_the_audience(db: PgPool) {
    compare(&db, (Close, "CLOSE_FRIENDS"), (Close, "FRIENDS")).await;
}

#[sqlx::test(migrations = "./migrations")]
async fn a_friend_cannot_tell_that_a_post_is_for_close_friends(db: PgPool) {
    compare(&db, (Friend, "CLOSE_FRIENDS"), (Friend, "ONLY_ME")).await;
}

#[sqlx::test(migrations = "./migrations")]
async fn a_declined_person_cannot_tell(db: PgPool) {
    compare(&db, (Declined, "FRIENDS"), (Pending, "FRIENDS")).await;
}

#[sqlx::test(migrations = "./migrations")]
async fn a_former_friend_is_a_stranger(db: PgPool) {
    compare(&db, (Former, "FRIENDS"), (Stranger, "FRIENDS")).await;
}

/// One step of a story: who acts, and how. `{author}` and `{viewer}` stand for the IDs.
type Step = (Who, &'static str, &'static str);

/// Plays the same story after a pending and after a declined request. The sender must see the same all the way.
/// Returns the relationship that the author sees at the end of each.
async fn play(db: &PgPool, story: &[Step]) -> [String; 2] {
    let mut results = Vec::new();
    let mut problems = Vec::new();
    for who in [Pending, Declined] {
        let world = World::new(db, who, "FRIENDS", false).await;
        let (author, viewer) = (world.target.person, world.viewer.unwrap());
        let mut seen = vec![("the start".to_owned(), view(&world, viewer).await)];
        for (actor, method, path) in story {
            let path = path.replace("{author}", &author.to_string()).replace("{viewer}", &viewer.to_string());
            let actor_id = if *actor == Author { author } else { viewer };
            let answer = world.ask(Some(actor_id), method, &path, Value::Null).await.plain();
            let mut after = view(&world, viewer).await;
            if *actor != Author {
                after.push(("the answer".to_owned(), answer));
            }
            seen.push((format!("{method} {path} by {actor:?}"), after));
        }
        let end = relationship(&world.get(author, &format!("/users/{viewer}")).await.body).to_owned();
        problems.append(&mut world.problems.borrow_mut());
        results.push((seen, end));
    }
    let [(pending, pending_end), (declined, declined_end)] = results.try_into().unwrap();
    for ((step, before), (_, after)) in pending.iter().zip(&declined) {
        for ((place, one), (_, other)) in before.iter().zip(after) {
            if one != other {
                problems.push(format!("after {step}, {place}:\n  pending:  {one:?}\n  declined: {other:?}"));
            }
        }
    }
    finish(problems);
    [pending_end, declined_end]
}

const SEND: Step = (Pending, "POST", "/friend-requests/{author}");
const CANCEL: Step = (Pending, "DELETE", "/friend-requests/{author}");
const AUTHOR_ASKS: Step = (Author, "POST", "/friend-requests/{viewer}");

#[sqlx::test(migrations = "./migrations")]
async fn declined_looks_pending_through_every_story(db: PgPool) {
    let sent_again = [SEND, CANCEL, CANCEL, SEND, SEND, CANCEL, SEND];
    assert_eq!(play(&db, &sent_again).await, ["REQUEST_RECEIVED", "NONE"]);

    let others = [
        (Pending, "DELETE", "/friends/{author}"),
        (Pending, "POST", "/friend-requests/{author}/accept"),
        (Pending, "POST", "/friend-requests/{author}/decline"),
        (Pending, "PUT", "/close-friends/{author}"),
        (Pending, "DELETE", "/blocks/{author}"),
        CANCEL,
        (Pending, "DELETE", "/friends/{author}"),
        (Pending, "POST", "/friend-requests/{author}/accept"),
        (Pending, "POST", "/friend-requests/{author}/decline"),
    ];
    assert_eq!(play(&db, &others).await, ["NONE", "NONE"]);

    // The author's own request makes both friends, unless the sender took theirs back.
    assert_eq!(play(&db, &[AUTHOR_ASKS]).await, ["FRIEND", "FRIEND"]);
    assert_eq!(play(&db, &[CANCEL, SEND, AUTHOR_ASKS]).await, ["FRIEND", "FRIEND"]);
    assert_eq!(play(&db, &[CANCEL, AUTHOR_ASKS]).await, ["REQUEST_SENT", "REQUEST_SENT"]);
    assert_eq!(play(&db, &[CANCEL, AUTHOR_ASKS, SEND]).await, ["FRIEND", "FRIEND"]);

    let author_blocks =
        [(Author, "PUT", "/blocks/{viewer}"), SEND, CANCEL, (Author, "DELETE", "/blocks/{viewer}"), CANCEL];
    assert_eq!(play(&db, &author_blocks).await, ["NONE", "NONE"]);
    let sender_blocks = [(Pending, "PUT", "/blocks/{author}"), (Pending, "DELETE", "/blocks/{author}")];
    assert_eq!(play(&db, &sender_blocks).await, ["NONE", "NONE"]);
    let [block, unblock] = sender_blocks;
    assert_eq!(play(&db, &[block, unblock, SEND, CANCEL, SEND]).await, ["REQUEST_RECEIVED", "NONE"]);
    assert_eq!(play(&db, &[block, unblock, AUTHOR_ASKS]).await, ["REQUEST_SENT", "REQUEST_SENT"]);
    assert_eq!(play(&db, &[CANCEL, block, unblock, SEND, AUTHOR_ASKS]).await, ["FRIEND", "FRIEND"]);
}

/// The person who declined is not asked again, whatever the sender does.
#[sqlx::test(migrations = "./migrations")]
async fn a_declined_request_never_comes_back(db: PgPool) {
    let world = World::new(&db, Declined, "FRIENDS", true).await;
    let (author, viewer) = (world.target.person, world.viewer.unwrap());
    let mut blocked = false;
    for (method, kind) in [
        ("POST", "friend-requests"),
        ("DELETE", "friend-requests"),
        ("POST", "friend-requests"),
        ("POST", "friend-requests"),
        ("DELETE", "friend-requests"),
        ("DELETE", "friend-requests"),
        ("PUT", "blocks"),
        ("PUT", "blocks"),
        ("DELETE", "blocks"),
        ("POST", "friend-requests"),
        ("PUT", "blocks"),
        ("DELETE", "blocks"),
        ("DELETE", "blocks"),
        ("DELETE", "friend-requests"),
        ("POST", "friend-requests"),
    ] {
        let path = format!("/{kind}/{author}");
        assert_eq!(world.ask(Some(viewer), method, &path, Value::Null).await.status, 200);
        if kind == "blocks" {
            blocked = method == "PUT";
        }
        for filter in ["RECEIVED", "SENT", "FRIENDS"] {
            let list = world.get(author, &format!("/people?filter={filter}")).await;
            assert!(list.status == 200 && !list.contains(viewer), "{method} {kind}, {filter}: {list:?}");
        }
        if blocked {
            continue;
        }
        let profile = world.get(author, &format!("/users/{viewer}")).await;
        assert_eq!(relationship(&profile.body), "NONE", "{method} {kind}: {profile:?}");
    }
    finish(world.problems.take());
}

/// The usernames of a list, read one at a time so that every position is used.
async fn sent_to(world: &World, who: Uuid) -> Vec<String> {
    let (mut names, mut cursor) = (Vec::new(), String::new());
    for _ in 0..10 {
        let page = world.get(who, &format!("/people?filter=SENT&limit=1{cursor}")).await;
        assert_eq!(page.status, 200, "{page:?}");
        let items = page.body["items"].as_array().unwrap();
        names.extend(items.iter().map(|p| p["user"]["username"].as_str().unwrap().to_owned()));
        match page.body["nextCursor"].as_str() {
            Some(next) => cursor = format!("&cursor={next}"),
            None => return names,
        }
    }
    panic!("the list does not end: {names:?}")
}

/// The order of sent requests and the day they disappear depend only on when they were sent (R17).
#[sqlx::test(migrations = "./migrations")]
async fn order_and_age_do_not_reveal_a_declined_request(db: PgPool) {
    let world = World::new(&db, Stranger, "FRIENDS", false).await;
    let sender = world.viewer.unwrap();
    let mut people = Vec::new();
    for (days, name, status) in [
        (4, "asked_a", "PENDING"),
        (3, "asked_b", "DECLINED"),
        (2, "asked_c", "PENDING"),
        (1, "asked_d", "DECLINED"),
    ] {
        let id = Uuid::new_v4();
        add_person(&db, id, name).await;
        relate(&db, sender, id, status).await;
        set_sent(&db, sender, id, days).await;
        people.push(id);
    }
    // Answered in another order than sent.
    execute(&db, "UPDATE friendships SET responded_at = now() WHERE status = 'DECLINED' AND $1 IN (user_low, user_high)", &[people[1]]).await;
    assert_eq!(sent_to(&world, sender).await, ["asked_d", "asked_c", "asked_b", "asked_a"]);

    // Sending again without cancelling changes nothing. After cancelling, the request is new.
    for id in [people[0], people[1]] {
        world.ask(Some(sender), "POST", &format!("/friend-requests/{id}"), Value::Null).await;
    }
    assert_eq!(sent_to(&world, sender).await, ["asked_d", "asked_c", "asked_b", "asked_a"]);
    for id in [people[1], people[0]] {
        for method in ["DELETE", "POST"] {
            world.ask(Some(sender), method, &format!("/friend-requests/{id}"), Value::Null).await;
        }
    }
    assert_eq!(sent_to(&world, sender).await, ["asked_a", "asked_b", "asked_d", "asked_c"]);

    for (id, days) in people.iter().zip([31, 31, 29, 29]) {
        set_sent(&db, sender, *id, days).await;
    }
    Worker::new(db.clone(), None, None, None).tick().await;
    let mut left = sent_to(&world, sender).await;
    left.sort();
    assert_eq!(left, ["asked_c", "asked_d"]);
    finish(world.problems.take());
}

async fn set_sent(db: &PgPool, sender: Uuid, person: Uuid, days: i32) {
    sqlx::query(
        "UPDATE friendships SET created_at = now() - $3 * interval '1 day'
         WHERE user_low = LEAST($1, $2) AND user_high = GREATEST($1, $2)",
    )
    .bind(sender)
    .bind(person)
    .bind(days)
    .execute(db)
    .await
    .unwrap();
}

/// The own list works, and the person on it reads the same as before.
#[sqlx::test(migrations = "./migrations")]
async fn the_close_friends_list_is_only_for_its_owner(db: PgPool) {
    let world = World::new(&db, Friend, "FRIENDS", false).await;
    let (author, friend) = (world.target.person, world.viewer.unwrap());
    for (method, on) in [("PUT", true), ("DELETE", false)] {
        let before = view(&world, friend).await;
        let answer = world.ask(Some(author), method, &format!("/close-friends/{friend}"), Value::Null).await;
        assert_eq!(answer.body, json!({ "kind": "FRIEND", "isCloseFriend": on }));
        assert_eq!(view(&world, friend).await, before, "after {method}");
        assert_eq!(world.get(author, "/people?filter=CLOSE_FRIENDS").await.contains(friend), on);
        let profile = world.get(author, &format!("/users/{friend}")).await;
        assert_eq!(profile.body["relationship"]["isCloseFriend"], json!(on));
    }
    finish(world.problems.take());
}

// Lists and details

#[sqlx::test(migrations = "./migrations")]
async fn lists_hold_only_ones_own_people(db: PgPool) {
    let mut problems = Vec::new();
    // For each viewer: the lists that name the author, and the author's lists that name the viewer.
    for (who, own, authors) in [
        (Close, &["FRIENDS"][..], &["FRIENDS", "CLOSE_FRIENDS"][..]),
        (Friend, &["FRIENDS"], &["FRIENDS"]),
        (Pending, &["SENT"], &["RECEIVED"]),
        (Declined, &["SENT"], &[]),
        (Received, &["RECEIVED"], &["SENT"]),
        (Former, &[], &[]),
        (Stranger, &[], &[]),
        (Blocked, &[], &["BLOCKED"]),
        (Blocker, &["BLOCKED"], &[]),
        (Deleting, &[], &[]),
    ] {
        let world = World::new(&db, who, "FRIENDS", false).await;
        let (author, viewer) = (world.target.person, world.viewer.unwrap());
        for filter in ["FRIENDS", "CLOSE_FRIENDS", "SENT", "RECEIVED", "BLOCKED"] {
            let path = format!("/people?filter={filter}");
            for (asker, person, lists) in [(viewer, author, own), (author, viewer, authors)] {
                if who == Deleting && asker == viewer {
                    continue;
                }
                let list = world.get(asker, &path).await;
                let right = list.status == 200 && list.contains(person) == lists.contains(&filter);
                world.check(right, || format!("{who:?} {path} asked by {asker}: {list:?}"));
            }
        }
        problems.append(&mut world.problems.borrow_mut());
    }
    finish(problems);
}

#[sqlx::test(migrations = "./migrations")]
async fn details_are_for_friends(db: PgPool) {
    let mut problems = Vec::new();
    for who in [Author, Close, Friend, Pending, Declined, Received, Former, Stranger] {
        let world = World::new(&db, who, "FRIENDS", false).await;
        let author = world.target.person;
        let profile = world.get(world.viewer.unwrap(), &format!("/users/{author}")).await.body;
        let user = json!({ "id": author, "username": "the_author", "displayName": "the_author", "avatarVersion": author });
        let (bio, activities) = if matches!(who, Author | Close | Friend) {
            (json!("Invented bio"), json!(["RUNNING"]))
        } else {
            (Value::Null, json!([]))
        };
        let right = profile["user"] == user
            && profile["bio"] == bio
            && profile["preferredActivities"] == activities
            && profile["relationship"]["isCloseFriend"] == json!(false);
        world.check(right, || format!("{who:?} reads {profile}"));
        problems.append(&mut world.problems.borrow_mut());
    }
    finish(problems);
}

// Comments and reactions of people in a block (R23, R24)

/// The counts of the post in every answer that holds it.
async fn check_counts(world: &World, label: &str, reader: Uuid, comments: i64, reactions: i64) {
    let post = world.target.post;
    let author = world.target.person;
    for path in [format!("/posts/{post}"), "/feed".into(), format!("/users/{author}/posts")] {
        let answer = world.get(reader, &path).await;
        let found = answer.body["items"].as_array().map_or(Some(&answer.body), |items| items.first());
        let Some(found) = found else {
            world.problem(format!("{label}: {path} is empty for {reader}"));
            continue;
        };
        let sum: i64 = found["reactions"]
            .as_array()
            .map_or(-1, |all| all.iter().filter_map(|r| r["count"].as_i64()).sum());
        let right = found["commentCount"] == json!(comments) && sum == reactions;
        world.check(right, || {
            format!("{label}: {path} for {reader}: expected {comments} comments, {reactions} reactions, got {found}")
        });
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn blocked_people_leave_comments_and_counts(db: PgPool) {
    let (author, viewer, writer) = (Uuid::from_u128(0xa0), Uuid::from_u128(0xb0), Uuid::from_u128(0xc0));
    let mut problems = Vec::new();
    // Who blocks whom, whether the writer leaves, and who still sees the writer's comment: viewer, author, other.
    for (label, pair, sees) in [
        ("nobody blocks", None, [true, true, true]),
        ("viewer blocks writer", Some((viewer, writer)), [false, true, true]),
        ("writer blocks viewer", Some((writer, viewer)), [false, true, true]),
        ("author blocks writer", Some((author, writer)), [false, false, false]),
        ("writer blocks author", Some((writer, author)), [false, false, false]),
        ("writer leaves", None, [false, false, false]),
        ("writer is no longer a friend", None, [true, true, true]),
    ] {
        let world = World::new(&db, Friend, "FRIENDS", false).await;
        let other = Uuid::from_u128(0xd0);
        add_person(&db, other, "another").await;
        befriend(&db, other, author).await;
        let own = Uuid::from_u128(0xf1);
        add_comment(&db, own, world.target.post, viewer).await;
        if let Some((blocker, blocked)) = pair {
            let answer = world.ask(Some(blocker), "PUT", &format!("/blocks/{blocked}"), Value::Null).await;
            assert_eq!(answer.status, 200, "{answer:?}");
        }
        match label {
            "writer leaves" => ask_deletion(&db, writer).await,
            "writer is no longer a friend" => {
                world.ask(Some(writer), "DELETE", &format!("/friends/{author}"), Value::Null).await;
            }
            _ => {}
        }
        for (reader, shown) in [viewer, author, other].into_iter().zip(sees) {
            check_reader(&world, label, reader, shown, own).await;
        }
        // The other direction: the writer can still see the post and must not see the viewer.
        if pair.is_some_and(|(a, b)| [a, b].contains(&viewer)) {
            let list = world.get(writer, &format!("/posts/{}/comments", world.target.post)).await;
            world.check(list.status == 200 && !list.contains(viewer), || {
                format!("{label}: writer reads {list:?}")
            });
            check_counts(&world, label, writer, 1, 1).await;
        }
        problems.append(&mut world.problems.borrow_mut());
    }
    finish(problems);
}

async fn check_reader(world: &World, label: &str, reader: Uuid, shown: bool, own: Uuid) {
    let Target { person: author, post, comment, .. } = world.target;
    let list = world.get(reader, &format!("/posts/{post}/comments")).await;
    let right = list.status == 200 && list.contains(comment) == shown && list.contains(own);
    world.check(right, || format!("{label}: {reader} reads {list:?}"));
    for item in list.body["items"].as_array().into_iter().flatten() {
        let may_delete = reader == author || item["author"]["id"] == json!(reader);
        world.check(item["canDelete"] == json!(may_delete), || format!("{label}: {reader} got {item}"));
    }
    check_counts(world, label, reader, 1 + i64::from(shown), i64::from(shown)).await;

    let report =
        |id: Uuid| json!({ "targetKind": "COMMENT", "targetId": id, "reason": "SPAM", "details": null });
    let missing = world.ask(Some(reader), "POST", "/reports", report(Uuid::new_v4())).await;
    let answer = world.ask(Some(reader), "POST", "/reports", report(comment)).await;
    let right = if shown { answer.status == 204 } else { answer == missing };
    world.check(right && missing.status == 404, || {
        format!("{label}: {reader} reports: {answer:?}, {missing:?}")
    });

    if reader != author {
        let missing =
            world.ask(Some(reader), "DELETE", &format!("/comments/{}", Uuid::new_v4()), Value::Null).await;
        let answer = world.ask(Some(reader), "DELETE", &format!("/comments/{comment}"), Value::Null).await;
        let right = if shown { answer.status == 403 } else { answer == missing };
        world.check(right, || {
            format!("{label}: {reader} deletes a comment shown: {shown}\n  answer:  {answer:?}\n  missing: {missing:?}")
        });
    }
}

/// The post's author may delete any comment on a post they can see, also one they are not shown (R24).
#[sqlx::test(migrations = "./migrations")]
async fn the_author_may_delete_comments_of_blocked_people(db: PgPool) {
    let world = World::new(&db, Author, "FRIENDS", false).await;
    let Target { person: author, comment, .. } = world.target;
    world.ask(Some(author), "PUT", &format!("/blocks/{}", world.writer), Value::Null).await;
    let answer = world.ask(Some(author), "DELETE", &format!("/comments/{comment}"), Value::Null).await;
    assert_eq!(answer.status, 204, "{answer:?}");
}

/// A writer may always delete their own comment, also on a post they can no longer see (R24).
#[sqlx::test(migrations = "./migrations")]
async fn writers_may_always_delete_their_own_comments(db: PgPool) {
    let mut problems = Vec::new();
    for visibility in ["ONLY_ME", "FRIENDS", "CLOSE_FRIENDS"] {
        for who in EVERYONE {
            let world = World::new(&db, who, visibility, false).await;
            let own = Uuid::from_u128(0xf1);
            if !matches!(who, SignedOut | NoProfile) {
                add_comment(&db, own, world.target.post, world.viewer.unwrap()).await;
            }
            let expected = if who.is_member() { 204 } else { 401 };
            let answer = world.ask(world.viewer, "DELETE", &format!("/comments/{own}"), Value::Null).await;
            world.check(answer.status == expected, || format!("{who:?} ({visibility}): {answer:?}"));
            problems.append(&mut world.problems.borrow_mut());
        }
    }
    finish(problems);
}

// Reports about people and comments (R25)

#[sqlx::test(migrations = "./migrations")]
async fn a_report_about_a_person_reveals_nothing(db: PgPool) {
    let report =
        |id: Uuid| json!({ "targetKind": "USER", "targetId": id, "reason": "OTHER", "details": null });
    let mut problems = Vec::new();
    for who in EVERYONE {
        for leaving in [false, true] {
            let world = World::new(&db, who, "FRIENDS", false).await;
            if leaving && who != Author {
                ask_deletion(&db, world.target.person).await;
            }
            let missing = world.ask(world.viewer, "POST", "/reports", report(Uuid::new_v4())).await;
            let answer = world.ask(world.viewer, "POST", "/reports", report(world.target.person)).await;
            let right = match who {
                Author => answer.status == 409 && missing.status == 204,
                _ => answer == missing && answer.status == if who.is_member() { 204 } else { 401 },
            };
            world.check(right, || format!("{who:?}, leaving: {leaving}\n  {answer:?}\n  {missing:?}"));
            let stored: i64 =
                sqlx::query_scalar("SELECT count(*) FROM content_reports").fetch_one(&db).await.unwrap();
            let expected = i64::from(who.is_member() && who != Author);
            world.check(stored == expected, || {
                format!("{who:?}, leaving: {leaving}: {stored} reports stored")
            });
            problems.append(&mut world.problems.borrow_mut());
        }
    }
    finish(problems);
}

#[sqlx::test(migrations = "./migrations")]
async fn a_comment_can_be_reported_by_those_who_see_it(db: PgPool) {
    let report =
        |id: Uuid| json!({ "targetKind": "COMMENT", "targetId": id, "reason": "SPAM", "details": null });
    let mut problems = Vec::new();
    for visibility in VISIBILITIES {
        for who in EVERYONE {
            let world = World::new(&db, who, visibility, false).await;
            let missing = world.ask(world.viewer, "POST", "/reports", report(Uuid::new_v4())).await;
            let answer = world.ask(world.viewer, "POST", "/reports", report(world.target.comment)).await;
            let right = match who {
                _ if !who.is_member() => answer.status == 401 && answer == missing,
                // The writer is not in the group, so not even the author sees the comment.
                _ if who.may_see(visibility) && visibility != "SELECTED_GROUP" => answer.status == 204,
                _ => answer.status == 404 && answer == missing,
            };
            world.check(right, || format!("{who:?} ({visibility})\n  {answer:?}\n  {missing:?}"));
            problems.append(&mut world.problems.borrow_mut());
        }
    }
    // One's own comment gives a conflict.
    let world = World::new(&db, Friend, "FRIENDS", false).await;
    let own = world.ask(Some(world.writer), "POST", "/reports", report(world.target.comment)).await;
    world.check(own.status == 409, || format!("own comment: {own:?}"));
    problems.append(&mut world.problems.borrow_mut());
    finish(problems);
}

// Identifiers and codes of other people

/// 409 without fields for a foreign ID, after all other checks (R30). Foreign pictures look missing (R22).
#[sqlx::test(migrations = "./migrations")]
async fn foreign_ids_say_nothing_more(db: PgPool) {
    let mut problems = Vec::new();
    for who in EVERYONE.into_iter().filter(|w| w.is_member() && *w != Author) {
        let world = World::new(&db, who, "FRIENDS", false).await;
        let (target, own) = (&world.target, world.own_picture);
        let ask = |path: &'static str, body: Value| world.ask(world.viewer, "POST", path, body);
        let conflict = json!({ "title": "Conflict", "status": 409, "code": "CONFLICT" });
        let post = |id: Uuid, media: Uuid| json!({ "id": id, "mediaIds": [media] });

        let taken = ask("/posts", post(target.post, own)).await;
        world.check(taken.body == conflict, || format!("{who:?} post ID: {taken:?}"));
        let taken =
            ask("/media/uploads", json!({ "id": target.unused, "contentType": "image/jpeg", "byteSize": 9 }))
                .await;
        world.check(taken.body == conflict, || format!("{who:?} media ID: {taken:?}"));

        let missing = ask("/posts", post(Uuid::new_v4(), Uuid::new_v4())).await;
        let fields = json!([{ "field": "mediaIds", "reason": "notReady" }]);
        world.check(missing.status == 422 && missing.body["fields"] == fields, || {
            format!("{who:?} {missing:?}")
        });
        for (label, body) in [
            ("foreign", post(Uuid::new_v4(), target.unused)),
            ("used", post(Uuid::new_v4(), target.media)),
            ("foreign, with a foreign post ID", post(target.post, target.unused)),
        ] {
            let answer = ask("/posts", body).await;
            world.check(answer == missing, || format!("{who:?} {label}\n  {answer:?}\n  {missing:?}"));
        }

        let avatar = |id: Uuid| world.ask(world.viewer, "PUT", "/me/avatar", json!({ "mediaId": id }));
        let (missing, foreign) = (avatar(Uuid::new_v4()).await, avatar(target.unused).await);
        world.check(missing.status == 422 && foreign == missing, || {
            format!("{who:?} {foreign:?} {missing:?}")
        });

        check_comment_ids(&world, who).await;
        problems.append(&mut world.problems.borrow_mut());
    }
    finish(problems);
}

async fn check_comment_ids(world: &World, who: Who) {
    let target = &world.target;
    let ask = |post: Uuid, id: Uuid, body: &'static str| async move {
        let path = format!("/posts/{post}/comments");
        world.ask(world.viewer, "POST", &path, json!({ "id": id, "body": body })).await
    };
    let missing = ask(Uuid::new_v4(), target.comment, "Invented").await;
    let answer = ask(target.post, target.comment, "Invented").await;
    let right = if who.may_see("FRIENDS") {
        answer.status == 409 && answer.body["fields"].is_null()
    } else {
        answer == missing
    };
    world.check(right && missing.status == 404, || format!("{who:?} comment ID: {answer:?} {missing:?}"));
    if who.may_see("FRIENDS") {
        let empty = ask(target.post, target.comment, " ").await;
        world.check(empty.status == 422, || format!("{who:?} empty comment: {empty:?}"));
    }
}

/// The ID of one's own deleted or removed post never makes a post again (R22).
#[sqlx::test(migrations = "./migrations")]
async fn a_deleted_post_id_stays_dead(db: PgPool) {
    for gone in [Gone::PostDeleted, Gone::ContentDeleted, Gone::Removed] {
        let world = World::new(&db, Author, "FRIENDS", false).await;
        world.lose(gone).await;
        // Deleting content also deletes unused pictures, so the author needs a new one.
        let picture = Uuid::new_v4();
        add_picture(&db, picture, world.target.person).await;
        let body = json!({ "id": world.target.post, "mediaIds": [picture] });
        let answer = world.ask(world.viewer, "POST", "/posts", body).await;
        let missing = world.get(world.target.person, &format!("/posts/{}", Uuid::new_v4())).await;
        assert_eq!(answer, missing, "{gone:?}");
        assert_eq!(answer.status, 404);
        let feed = world.get(world.target.person, "/feed").await;
        assert!(!feed.contains(world.target.post), "{gone:?} {feed:?}");
    }
}

/// Every code that cannot be used gives the same answer.
#[sqlx::test(migrations = "./migrations")]
async fn unusable_codes_look_the_same(db: PgPool) {
    let enter = |code: &str| json!({ "code": code });
    let unknown = {
        let world = World::new(&db, Stranger, "FRIENDS", false).await;
        world.ask(world.viewer, "POST", "/invites/accept", enter("ZZZZZ99999")).await
    };
    assert_eq!(unknown.status, 404);
    for reason in ["used", "expired", "cancelled", "own", "blocked", "blocker", "leaving"] {
        let who = match reason {
            "own" => Author,
            "blocked" => Blocked,
            "blocker" => Blocker,
            _ => Stranger,
        };
        let world = World::new(&db, who, "FRIENDS", false).await;
        let author = world.target.person;
        let code = enter(&world.target.code);
        match reason {
            "used" => {
                let other = Uuid::new_v4();
                add_person(&db, other, "another").await;
                let used = world.ask(Some(other), "POST", "/invites/accept", code.clone()).await;
                assert_eq!(used.status, 200, "{used:?}");
            }
            "expired" => {
                execute(&db, "UPDATE friend_invites SET expires_at = now() - interval '1 second'", &[]).await;
            }
            "cancelled" => {
                assert_eq!(world.ask(Some(author), "DELETE", "/invites", Value::Null).await.status, 204);
            }
            "leaving" => ask_deletion(&db, author).await,
            _ => {}
        }
        let answer = world.ask(world.viewer, "POST", "/invites/accept", code).await;
        assert_eq!(answer, unknown, "{reason}");
    }
}

// Changes take effect at the next request

/// Narrowing the audience, leaving the close-friends list and removing the friendship each end access at once.
#[sqlx::test(migrations = "./migrations")]
async fn access_ends_with_the_next_request(db: PgPool) {
    for (who, visibility, method, path, body) in [
        (Friend, "FRIENDS", "PATCH", "/posts/{post}", json!({ "visibility": "CLOSE_FRIENDS" })),
        (Close, "FRIENDS", "PATCH", "/posts/{post}", json!({ "visibility": "ONLY_ME" })),
        (Close, "CLOSE_FRIENDS", "DELETE", "/close-friends/{viewer}", Value::Null),
        (Close, "CLOSE_FRIENDS", "DELETE", "/friends/{viewer}", Value::Null),
        (Friend, "FRIENDS", "PUT", "/blocks/{viewer}", Value::Null),
    ] {
        let world = World::new(&db, who, visibility, false).await;
        let (viewer, Target { person: author, post, media, .. }) = (world.viewer.unwrap(), &world.target);
        let paths = [
            format!("/posts/{post}"),
            format!("/posts/{post}/media/{media}"),
            format!("/posts/{post}/comments"),
        ];
        for path in &paths {
            assert_eq!(world.get(viewer, path).await.status, 200, "{path}");
        }
        let change = path.replace("{post}", &post.to_string()).replace("{viewer}", &viewer.to_string());
        assert_eq!(world.ask(Some(*author), method, &change, body).await.status, 200, "{method} {path}");
        let missing = world.get(viewer, &format!("/posts/{}", Uuid::new_v4())).await;
        for path in &paths {
            assert_eq!(world.get(viewer, path).await, missing, "{method} {change}, then {path}");
        }
        assert!(!world.get(viewer, "/feed").await.contains(*post));
        finish(world.problems.take());
    }
}

/// Deleting needs a Google sign-in from the last 5 minutes (R10), except for someone already being deleted (R9).
#[sqlx::test(migrations = "./migrations")]
async fn deleting_needs_a_recent_sign_in(db: PgPool) {
    let sign_ins = [
        ("old", json!([{ "method": "oauth", "timestamp": now() - 330 }])),
        ("future", json!([{ "method": "oauth", "timestamp": now() + 60 }])),
        ("other method", json!([{ "method": "password", "timestamp": now() }])),
        (
            "refreshed",
            json!([{ "method": "oauth", "timestamp": now() - 3600 }, { "method": "token_refresh", "timestamp": now() }]),
        ),
        ("none", json!([])),
    ];
    for (who, content, account) in [(Stranger, 403, 403), (NoProfile, 401, 403), (Deleting, 401, 204)] {
        let world = World::new(&db, who, "FRIENDS", false).await;
        for (label, amr) in &sign_ins {
            let mut claims = claims(world.viewer.unwrap());
            claims["amr"] = amr.clone();
            claims["iat"] = json!(now());
            let token = token_with(7, &claims);
            for (method, path, expected) in
                [("DELETE", "/api/v1/me/content", content), ("POST", "/api/v1/me/deletion", account)]
            {
                let (status, body) = send(&world.app, method, path, Some(&token), None).await;
                assert_eq!(status.as_u16(), expected, "{who:?} {label} {path} {body}");
                if expected != 204 {
                    assert_eq!(body["code"], "UNAUTHENTICATED", "{who:?} {label} {path}");
                }
            }
        }
    }
}
