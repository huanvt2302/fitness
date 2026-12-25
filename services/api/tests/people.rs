//! Needs the services in `compose.test.yml`. Each test gets its own empty database.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode},
};
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

const OK: StatusCode = StatusCode::OK;
const NOT_FOUND: StatusCode = StatusCode::NOT_FOUND;

async fn call(app: &Router, who: Uuid, method: &str, path: &str) -> (StatusCode, Value) {
    send(app, method, &format!("/api/v1{path}"), Some(&token(who)), None).await
}

async fn enter(app: &Router, who: Uuid, code: &str) -> (StatusCode, Value) {
    let body = Some(json!({ "code": code }));
    send(app, "POST", "/api/v1/invites/accept", Some(&token(who)), body).await
}

/// The relationship that `who` sees on the other person's profile.
async fn kind(app: &Router, who: Uuid, other: Uuid) -> String {
    let (status, body) = call(app, who, "GET", &format!("/users/{other}")).await;
    if status == OK { body["relationship"]["kind"].as_str().unwrap().into() } else { status.as_str().into() }
}

async fn names(app: &Router, who: Uuid, path: &str) -> Vec<String> {
    let (status, body) = call(app, who, "GET", path).await;
    assert_eq!(status, OK, "{path} {body}");
    let items = body.as_array().or_else(|| body["items"].as_array()).unwrap();
    items.iter().map(|p| p["user"]["username"].as_str().unwrap().to_owned()).collect()
}

async fn execute(db: &PgPool, sql: &'static str, id: Uuid) {
    sqlx::query(sql).bind(id).execute(db).await.unwrap();
}

async fn count(db: &PgPool, sql: &'static str) -> i64 {
    sqlx::query_scalar(sql).fetch_one(db).await.unwrap()
}

async fn delete_soon(db: &PgPool, id: Uuid) {
    execute(db, "UPDATE profiles SET deletion_requested_at = now() WHERE id = $1", id).await;
}

const ROUTES: [(&str, &str); 17] = [
    ("GET", "/users?query=target"),
    ("GET", "/users/{}"),
    ("GET", "/users/{}/avatar"),
    ("GET", "/people?filter=FRIENDS"),
    ("POST", "/friend-requests/{}"),
    ("POST", "/friend-requests/{}/accept"),
    ("POST", "/friend-requests/{}/decline"),
    ("DELETE", "/friend-requests/{}"),
    ("DELETE", "/friends/{}"),
    ("PUT", "/close-friends/{}"),
    ("DELETE", "/close-friends/{}"),
    ("PUT", "/blocks/{}"),
    ("DELETE", "/blocks/{}"),
    ("POST", "/invites"),
    ("DELETE", "/invites"),
    ("POST", "/invites/accept"),
    ("PATCH", "/me"),
];

#[sqlx::test(migrations = "./migrations")]
async fn every_route_needs_an_active_person(db: PgPool) {
    let app = app(&db);
    let target = person(&db, "target").await;
    let leaving = person(&db, "leaving").await;
    delete_soon(&db, leaving).await;
    for (method, path) in ROUTES {
        let path = format!("/api/v1{}", path.replace("{}", &target.to_string()));
        for token in [None, Some(token(leaving)), Some(token(Uuid::new_v4()))] {
            let (status, problem) = send(&app, method, &path, token.as_deref(), None).await;
            assert_eq!((status, &problem["code"]), (StatusCode::UNAUTHORIZED, &json!("UNAUTHENTICATED")));
        }
    }
    assert_eq!(count(&db, "SELECT count(*) FROM friendships").await, 0);
}

#[sqlx::test(migrations = "./migrations")]
async fn a_hidden_person_looks_like_nobody(db: PgPool) {
    let app = app(&db);
    let me = person(&db, "viewer").await;
    let nobody = Uuid::new_v4();
    let mut hidden = Vec::new();
    for name in ["blocked_me", "leaving"] {
        hidden.push(person(&db, name).await);
        relate(&db, hidden[hidden.len() - 1], me, "PENDING").await;
    }
    block(&db, hidden[0], me).await;
    delete_soon(&db, hidden[1]).await;
    for (method, path) in ROUTES.iter().filter(|(_, path)| path.contains("{}")) {
        let absent = call(&app, me, method, &path.replace("{}", &nobody.to_string())).await;
        let expected = if path.starts_with("/blocks") && *method == "DELETE" { OK } else { NOT_FOUND };
        assert_eq!(absent.0, expected, "{method} {path}");
        for id in &hidden {
            let answer = call(&app, me, method, &path.replace("{}", &id.to_string())).await;
            assert_eq!(answer, absent, "{method} {path}");
        }
        // Nobody relates to themselves. Their own profile is the exception.
        if !path.starts_with("/users") {
            let own = call(&app, me, method, &path.replace("{}", &me.to_string())).await;
            assert_eq!(own, absent, "{method} {path} oneself");
        }
    }
    // Nothing was changed by trying.
    assert_eq!(count(&db, "SELECT count(*) FROM friendships WHERE status = 'PENDING'").await, 2);
    assert_eq!(count(&db, "SELECT count(*) FROM blocked_users").await, 1);
}

#[sqlx::test(migrations = "./migrations")]
async fn each_viewer_sees_what_the_relationship_allows(db: PgPool) {
    let app = app(&db);
    let target = person(&db, "target").await;
    execute(
        &db,
        "UPDATE profiles SET bio = 'about', preferred_activities = '{RUNNING,UNKNOWN}',
           avatar_object_key = 'avatars/x.jpg', avatar_version = 'v1' WHERE id = $1",
        target,
    )
    .await;
    // Name, status with the viewer as sender or recipient, what the viewer sees, and whether details show.
    let viewers = [
        ("friend", Some(("ACCEPTED", true)), "FRIEND", true),
        ("close", Some(("ACCEPTED", false)), "FRIEND", true),
        ("asked", Some(("PENDING", true)), "REQUEST_SENT", false),
        ("declined", Some(("DECLINED", true)), "REQUEST_SENT", false),
        ("was_asked", Some(("PENDING", false)), "REQUEST_RECEIVED", false),
        ("did_decline", Some(("DECLINED", false)), "NONE", false),
        ("former", None, "NONE", false),
        ("unrelated", None, "NONE", false),
    ];
    for (name, link, expected, details) in viewers {
        let viewer = person(&db, name).await;
        if let Some((status, mine)) = link {
            let (from, to) = if mine { (viewer, target) } else { (target, viewer) };
            relate(&db, from, to, status).await;
        }
        if ["close", "former"].contains(&name) {
            sqlx::query("INSERT INTO close_friends (owner_id, member_id) VALUES ($1, $2)")
                .bind(target)
                .bind(viewer)
                .execute(&db)
                .await
                .unwrap();
        }
        let (status, body) = call(&app, viewer, "GET", &format!("/users/{target}")).await;
        assert_eq!(status, OK, "{name}");
        // Being on the other person's close-friends list is not told.
        assert_eq!(body["relationship"], json!({ "kind": expected, "isCloseFriend": false }), "{name}");
        let shown = if details { (json!("about"), json!(["RUNNING"])) } else { (Value::Null, json!([])) };
        assert_eq!((body["bio"].clone(), body["preferredActivities"].clone()), shown, "{name}");
        let (status, link) = call(&app, viewer, "GET", &format!("/users/{target}/avatar")).await;
        assert_eq!((status, &link["expiresInSeconds"]), (OK, &json!(60)), "{name}");
        let (_, found) = call(&app, viewer, "GET", "/users?query=targ").await;
        assert_eq!(found[0]["user"]["avatarVersion"], "v1");
        assert_eq!(found[0]["relationship"]["kind"], expected, "{name}");
        assert!(found[0].get("bio").is_none());
    }
    let (_, own) = call(&app, target, "GET", &format!("/users/{target}")).await;
    assert_eq!((&own["relationship"]["kind"], &own["bio"]), (&json!("MYSELF"), &json!("about")));
    for (name, by_target) in [("blocked", true), ("blocker", false)] {
        let viewer = person(&db, name).await;
        if by_target {
            block(&db, target, viewer).await
        } else {
            block(&db, viewer, target).await
        }
        for path in [format!("/users/{target}"), format!("/users/{target}/avatar")] {
            assert_eq!(call(&app, viewer, "GET", &path).await.0, NOT_FOUND, "{name}");
        }
        assert!(names(&app, viewer, "/users?query=target").await.is_empty());
    }
    let plain = person(&db, "plain").await;
    assert_eq!(call(&app, target, "GET", &format!("/users/{plain}/avatar")).await.0, NOT_FOUND);
}

#[sqlx::test(migrations = "./migrations")]
async fn search_matches_the_beginning_of_a_username(db: PgPool) {
    let app = app(&db);
    let me = person(&db, "an_me").await;
    for name in ["an_binh", "anxbinh", "binh_an", "an_hidden", "an_leaving"] {
        person(&db, name).await;
    }
    sqlx::query("UPDATE profiles SET searchable = false WHERE username = 'an_hidden'")
        .execute(&db)
        .await
        .unwrap();
    sqlx::query("UPDATE profiles SET deletion_requested_at = now() WHERE username = 'an_leaving'")
        .execute(&db)
        .await
        .unwrap();
    // `_` is an ordinary character here.
    assert_eq!(names(&app, me, "/users?query=an_").await, ["an_binh"]);
    assert_eq!(names(&app, me, "/users?query=%40AN_B").await, ["an_binh"]);
    assert_eq!(names(&app, me, "/users?query=an_hidden").await, Vec::<String>::new());
    for (query, reason) in [("an", "tooShort"), ("an%25%25", "format"), ("b%C3%ACnh", "format")] {
        let (status, problem) = call(&app, me, "GET", &format!("/users?query={query}")).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(problem["fields"], json!([{ "field": "query", "reason": reason }]));
    }
    assert_eq!(call(&app, me, "GET", "/users").await.0, StatusCode::BAD_REQUEST);
    for n in 0..25 {
        person(&db, &format!("many{n:02}")).await;
    }
    let found = names(&app, me, "/users?query=many").await;
    assert_eq!((found.len(), found[0].as_str(), found[19].as_str()), (20, "many00", "many19"));
}

#[sqlx::test(migrations = "./migrations")]
async fn requests_are_sent_answered_and_taken_back(db: PgPool) {
    let app = app(&db);
    let (an, binh, chi) = (person(&db, "lan").await, person(&db, "binh").await, person(&db, "chi").await);
    let to_binh = format!("/friend-requests/{binh}");
    for _ in 0..2 {
        let (status, body) = call(&app, an, "POST", &to_binh).await;
        assert_eq!((status, &body), (OK, &json!({ "kind": "REQUEST_SENT", "isCloseFriend": false })));
    }
    assert_eq!(kind(&app, binh, an).await, "REQUEST_RECEIVED");
    assert_eq!(names(&app, binh, "/people?filter=RECEIVED").await, ["lan"]);
    assert_eq!(names(&app, an, "/people?filter=SENT").await, ["binh"]);
    // Neither the sender nor a third person can answer it.
    for answer in ["accept", "decline"] {
        assert_eq!(call(&app, an, "POST", &format!("{to_binh}/{answer}")).await.0, NOT_FOUND);
        for other in [an, binh] {
            let path = format!("/friend-requests/{other}/{answer}");
            assert_eq!(call(&app, chi, "POST", &path).await.0, NOT_FOUND);
        }
    }
    assert_eq!(kind(&app, an, binh).await, "REQUEST_SENT");

    for _ in 0..2 {
        assert_eq!(call(&app, an, "DELETE", &to_binh).await.1["kind"], "NONE");
    }
    let accept = format!("/friend-requests/{an}/accept");
    assert_eq!(call(&app, binh, "POST", &accept).await.0, NOT_FOUND);
    call(&app, an, "POST", &to_binh).await;
    for _ in 0..2 {
        let (status, body) = call(&app, binh, "POST", &accept).await;
        assert_eq!((status, &body["kind"]), (OK, &json!("FRIEND")));
    }
    // A late answer or cancellation does not end the friendship.
    assert_eq!(call(&app, binh, "POST", &format!("/friend-requests/{an}/decline")).await.1["kind"], "FRIEND");
    assert_eq!(call(&app, an, "DELETE", &to_binh).await.1["kind"], "FRIEND");
    assert_eq!(names(&app, an, "/people?filter=FRIENDS").await, ["binh"]);
    assert_eq!(names(&app, binh, "/people?filter=FRIENDS").await, ["lan"]);

    // Asking someone who already asked makes both friends.
    call(&app, chi, "POST", &format!("/friend-requests/{an}")).await;
    assert_eq!(call(&app, an, "POST", &format!("/friend-requests/{chi}")).await.1["kind"], "FRIEND");
    assert_eq!(names(&app, an, "/people?filter=FRIENDS").await, ["chi", "binh"]);
    assert_eq!(count(&db, "SELECT count(*) FROM friendships").await, 2);
}

/// Everything a sender can ask for, about one recipient.
async fn sender_view(app: &Router, sender: Uuid, recipient: Uuid) -> Vec<(StatusCode, Value)> {
    let mut seen = Vec::new();
    for (method, path) in [
        ("GET", format!("/users/{recipient}")),
        ("GET", "/users?query=recipient".into()),
        ("GET", "/people?filter=SENT".into()),
        ("GET", "/people?filter=SENT&limit=1".into()),
        ("GET", "/people?filter=FRIENDS".into()),
        ("GET", "/people?filter=RECEIVED".into()),
        ("POST", format!("/friend-requests/{recipient}")),
        ("POST", format!("/friend-requests/{recipient}/accept")),
        ("POST", format!("/friend-requests/{recipient}/decline")),
        ("PUT", format!("/close-friends/{recipient}")),
        ("DELETE", format!("/friends/{recipient}")),
        ("GET", "/people?filter=SENT".into()),
    ] {
        seen.push(call(app, sender, method, &path).await);
    }
    seen
}

#[sqlx::test(migrations = "./migrations")]
async fn the_sender_cannot_notice_that_a_request_was_declined(db: PgPool) {
    let app = app(&db);
    let (sender, recipient) = (person(&db, "sender").await, person(&db, "recipient").await);
    // A second request, so that the order and the page marker are compared too.
    let other = person(&db, "zz_other").await;
    call(&app, sender, "POST", &format!("/friend-requests/{recipient}")).await;
    call(&app, sender, "POST", &format!("/friend-requests/{other}")).await;
    let before = sender_view(&app, sender, recipient).await;
    let decline = format!("/friend-requests/{sender}/decline");
    for _ in 0..2 {
        assert_eq!(
            call(&app, recipient, "POST", &decline).await,
            (OK, json!({ "kind": "NONE", "isCloseFriend": false }))
        );
    }
    assert_eq!(sender_view(&app, sender, recipient).await, before);
    assert!(names(&app, recipient, "/people?filter=RECEIVED").await.is_empty());

    // Taking it back and asking again looks like a new request, but does not reach the recipient.
    let path = format!("/friend-requests/{recipient}");
    for _ in 0..2 {
        assert_eq!(call(&app, sender, "DELETE", &path).await.1["kind"], "NONE");
    }
    assert_eq!(kind(&app, sender, recipient).await, "NONE");
    assert_eq!(names(&app, sender, "/people?filter=SENT").await, ["zz_other"]);
    assert_eq!(call(&app, sender, "POST", &path).await.1["kind"], "REQUEST_SENT");
    assert_eq!(names(&app, sender, "/people?filter=SENT").await, ["recipient", "zz_other"]);
    assert_eq!(kind(&app, recipient, sender).await, "NONE");
    assert!(names(&app, recipient, "/people?filter=RECEIVED").await.is_empty());

    // The sender still appears to be asking, so a request from the other side makes them friends.
    let back = format!("/friend-requests/{sender}");
    assert_eq!(call(&app, recipient, "POST", &back).await.1["kind"], "FRIEND");
}

#[sqlx::test(migrations = "./migrations")]
async fn someone_who_declined_a_withdrawn_request_may_ask(db: PgPool) {
    let app = app(&db);
    let (an, binh) = (person(&db, "lan").await, person(&db, "binh").await);
    relate(&db, an, binh, "DECLINED").await;
    call(&app, an, "DELETE", &format!("/friend-requests/{binh}")).await;
    assert_eq!(call(&app, binh, "POST", &format!("/friend-requests/{an}")).await.1["kind"], "REQUEST_SENT");
    assert_eq!(kind(&app, an, binh).await, "REQUEST_RECEIVED");
    assert_eq!(call(&app, an, "POST", &format!("/friend-requests/{binh}/accept")).await.1["kind"], "FRIEND");
}

#[sqlx::test(migrations = "./migrations")]
async fn pages_have_no_gaps_and_refuse_a_bad_marker(db: PgPool) {
    let app = app(&db);
    let me = person(&db, "viewer").await;
    for n in 0..45 {
        let friend = person(&db, &format!("friend{n:02}")).await;
        relate(&db, me, friend, "ACCEPTED").await;
    }
    // Equal times, so that only the ID keeps people apart.
    sqlx::query("UPDATE friendships SET responded_at = '2026-12-01T00:00:00.123456Z'")
        .execute(&db)
        .await
        .unwrap();
    let (mut seen, mut path, mut sizes) = (Vec::new(), "/people?filter=FRIENDS".to_owned(), Vec::new());
    loop {
        let (_, body) = call(&app, me, "GET", &path).await;
        let items = body["items"].as_array().unwrap();
        sizes.push(items.len());
        seen.extend(items.iter().map(|p| p["user"]["username"].as_str().unwrap().to_owned()));
        let Some(cursor) = body["nextCursor"].as_str() else { break };
        path = format!("/people?filter=FRIENDS&cursor={cursor}");
    }
    assert_eq!(sizes, [20, 20, 5]);
    seen.sort();
    seen.dedup();
    assert_eq!(seen.len(), 45);
    let (_, all) = call(&app, me, "GET", "/people?filter=FRIENDS&limit=1000").await;
    assert_eq!((all["items"].as_array().unwrap().len(), &all["nextCursor"]), (45, &Value::Null));
    for bad in ["?filter=FRIENDS&cursor=x", "?filter=OTHERS", "", "?filter=FRIENDS&limit=x"] {
        assert_eq!(call(&app, me, "GET", &format!("/people{bad}")).await.0, StatusCode::BAD_REQUEST, "{bad}");
    }
    // The largest possible time is not an error in the database.
    use base64::Engine;
    let far = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(format!("{}.{me}", i64::MAX));
    assert_eq!(call(&app, me, "GET", &format!("/people?filter=FRIENDS&cursor={far}")).await.0, OK);
}

#[sqlx::test(migrations = "./migrations")]
async fn removing_and_blocking_end_everything_at_once(db: PgPool) {
    let app = app(&db);
    let (an, binh, chi) = (person(&db, "lan").await, person(&db, "binh").await, person(&db, "chi").await);
    let befriend = async || {
        relate(&db, an, binh, "ACCEPTED").await;
        for (owner, member) in [(an, binh), (binh, an)] {
            let (status, body) = call(&app, owner, "PUT", &format!("/close-friends/{member}")).await;
            assert_eq!((status, &body["isCloseFriend"]), (OK, &json!(true)));
        }
    };
    befriend().await;
    for _ in 0..2 {
        assert_eq!(call(&app, binh, "DELETE", &format!("/friends/{an}")).await.1["kind"], "NONE");
    }
    assert_eq!(
        count(&db, "SELECT (SELECT count(*) FROM friendships) + (SELECT count(*) FROM close_friends)").await,
        0
    );

    befriend().await;
    let block_binh = format!("/blocks/{binh}");
    for _ in 0..2 {
        assert_eq!(
            call(&app, an, "PUT", &block_binh).await,
            (OK, json!({ "kind": "BLOCKED", "isCloseFriend": false }))
        );
    }
    assert_eq!(
        count(&db, "SELECT (SELECT count(*) FROM friendships) + (SELECT count(*) FROM close_friends)").await,
        0
    );
    assert_eq!(names(&app, an, "/people?filter=BLOCKED").await, ["binh"]);
    assert!(names(&app, binh, "/people?filter=BLOCKED").await.is_empty());
    for (who, other) in [(an, binh), (binh, an)] {
        assert_eq!(kind(&app, who, other).await, "404");
        assert_eq!(call(&app, who, "POST", &format!("/friend-requests/{other}")).await.0, NOT_FOUND);
    }
    // Trying to block back reveals nothing. Neither does unblocking, and it removes only one's own block.
    assert_eq!(call(&app, binh, "PUT", &format!("/blocks/{an}")).await.0, NOT_FOUND);
    for who in [binh, chi] {
        for other in [an, binh] {
            assert_eq!(call(&app, who, "DELETE", &format!("/blocks/{other}")).await.1["kind"], "NONE");
        }
    }
    assert_eq!(count(&db, "SELECT count(*) FROM blocked_users").await, 1);
    // Both blocked each other, for example from two old versions of the lists.
    block(&db, binh, an).await;
    assert_eq!(call(&app, an, "PUT", &block_binh).await.1["kind"], "BLOCKED");
    for _ in 0..2 {
        assert_eq!(call(&app, an, "DELETE", &block_binh).await.1["kind"], "NONE");
    }
    assert_eq!(kind(&app, an, binh).await, "404");
    call(&app, binh, "DELETE", &format!("/blocks/{an}")).await;
    assert_eq!((kind(&app, an, binh).await, kind(&app, binh, an).await), ("NONE".into(), "NONE".into()));

    // A blocked person who is being deleted leaves the list, and the block can still be removed.
    call(&app, an, "PUT", &block_binh).await;
    delete_soon(&db, binh).await;
    assert!(names(&app, an, "/people?filter=BLOCKED").await.is_empty());
    call(&app, an, "DELETE", &block_binh).await;
    assert_eq!(count(&db, "SELECT count(*) FROM blocked_users").await, 0);
}

#[sqlx::test(migrations = "./migrations")]
async fn close_friends_are_private(db: PgPool) {
    let app = app(&db);
    let (an, binh, chi) = (person(&db, "lan").await, person(&db, "binh").await, person(&db, "chi").await);
    relate(&db, an, binh, "ACCEPTED").await;
    relate(&db, an, chi, "PENDING").await;
    let before = call(&app, binh, "GET", &format!("/users/{an}")).await;
    for _ in 0..2 {
        let (_, body) = call(&app, an, "PUT", &format!("/close-friends/{binh}")).await;
        assert_eq!(body, json!({ "kind": "FRIEND", "isCloseFriend": true }));
    }
    assert_eq!(names(&app, an, "/people?filter=CLOSE_FRIENDS").await, ["binh"]);
    assert!(names(&app, binh, "/people?filter=CLOSE_FRIENDS").await.is_empty());
    assert_eq!(call(&app, binh, "GET", &format!("/users/{an}")).await, before);
    for method in ["PUT", "DELETE"] {
        assert_eq!(call(&app, an, method, &format!("/close-friends/{chi}")).await.0, NOT_FOUND);
    }
    for _ in 0..2 {
        let (_, body) = call(&app, an, "DELETE", &format!("/close-friends/{binh}")).await;
        assert_eq!(body, json!({ "kind": "FRIEND", "isCloseFriend": false }));
    }
}

async fn new_code(app: &Router, who: Uuid) -> String {
    let (status, invite) = call(app, who, "POST", "/invites").await;
    assert_eq!(status, OK, "{invite}");
    let days = (invite["expiresAtMs"].as_i64().unwrap() / 1000 - now()) as f64 / 86400.0;
    assert!((6.99..7.01).contains(&days), "{days}");
    invite["code"].as_str().unwrap().to_owned()
}

#[sqlx::test(migrations = "./migrations")]
async fn a_code_makes_two_people_friends_once(db: PgPool) {
    let app = app(&db);
    let (an, binh, chi) = (person(&db, "lan").await, person(&db, "binh").await, person(&db, "chi").await);
    // Turning search off does not matter, and an earlier decline is settled by the code.
    execute(&db, "UPDATE profiles SET searchable = false, bio = 'about' WHERE id = $1", an).await;
    relate(&db, binh, an, "DECLINED").await;
    let code = new_code(&app, an).await;
    let stored: Vec<u8> =
        sqlx::query_scalar("SELECT code_hash FROM friend_invites").fetch_one(&db).await.unwrap();
    assert_eq!(stored.len(), 32);
    let typed = format!(" {}-{} ", code[..5].to_lowercase(), &code[5..]);
    let (status, profile) = enter(&app, binh, &typed).await;
    assert_eq!((status, &profile["user"]["username"], &profile["bio"]), (OK, &json!("lan"), &json!("about")));
    assert_eq!(profile["relationship"]["kind"], "FRIEND");
    assert_eq!(kind(&app, an, binh).await, "FRIEND");
    let refused = enter(&app, chi, &code).await;
    assert_eq!(refused.0, NOT_FOUND);

    // Every code that cannot be used gets the same answer.
    assert_eq!(enter(&app, chi, "ABCDEFGHJK").await, refused);
    assert_eq!(enter(&app, chi, "short").await, refused);
    let own = new_code(&app, an).await;
    assert_eq!(enter(&app, an, &own).await, refused);
    block(&db, an, chi).await;
    assert_eq!(enter(&app, chi, &own).await, refused);
    sqlx::query("DELETE FROM blocked_users").execute(&db).await.unwrap();
    // A friend's mistake keeps the code.
    assert_eq!(enter(&app, binh, &own).await.0, OK);
    sqlx::query("UPDATE friend_invites SET expires_at = now()").execute(&db).await.unwrap();
    assert_eq!(enter(&app, chi, &own).await, refused);
    let last = new_code(&app, an).await;
    delete_soon(&db, an).await;
    assert_eq!(enter(&app, chi, &last).await, refused);
    execute(&db, "UPDATE profiles SET deletion_requested_at = NULL WHERE id = $1", an).await;
    assert_eq!(enter(&app, chi, &last).await.0, OK);
}

/// The phone did not hear the first answer and sends the code again.
#[sqlx::test(migrations = "./migrations")]
async fn a_used_code_can_be_repeated_only_by_the_person_who_used_it(db: PgPool) {
    let app = app(&db);
    let (an, binh, chi) = (person(&db, "lan").await, person(&db, "binh").await, person(&db, "chi").await);
    relate(&db, an, chi, "ACCEPTED").await;
    let code = new_code(&app, an).await;
    let first = enter(&app, binh, &code).await;
    assert_eq!(first.0, OK);
    let wrong = enter(&app, chi, "ABCDEFGHJK").await;
    let again = async || enter(&app, binh, &code).await;
    assert_eq!(again().await, first);
    // Cancelling is about open codes, and a used one no longer counts as open.
    for _ in 0..10 {
        new_code(&app, an).await;
    }
    assert_eq!(call(&app, an, "DELETE", "/invites").await.0, StatusCode::NO_CONTENT);
    assert_eq!(count(&db, "SELECT count(*) FROM friend_invites").await, 1);
    assert_eq!(again().await, first);
    // For everyone else it is a wrong code, also for the creator and for another friend of theirs.
    let dung = person(&db, "dung").await;
    for who in [chi, dung, an] {
        assert_eq!(enter(&app, who, &code).await, wrong);
    }

    // It never makes them friends a second time.
    assert_eq!(call(&app, an, "DELETE", &format!("/friends/{binh}")).await.0, OK);
    assert_eq!(again().await, wrong);
    assert_eq!(kind(&app, an, binh).await, "NONE");
    relate(&db, an, binh, "ACCEPTED").await;
    assert_eq!(again().await, first);
    delete_soon(&db, an).await;
    assert_eq!(again().await, wrong);
    execute(&db, "UPDATE profiles SET deletion_requested_at = NULL WHERE id = $1", an).await;
    assert_eq!(call(&app, an, "PUT", &format!("/blocks/{binh}")).await.0, OK);
    assert_eq!(again().await, wrong);
    assert_eq!(call(&app, an, "DELETE", &format!("/blocks/{binh}")).await.0, OK);
    assert_eq!(again().await, wrong);

    relate(&db, an, binh, "ACCEPTED").await;
    sqlx::query("UPDATE friend_invites SET expires_at = now()").execute(&db).await.unwrap();
    assert_eq!(again().await, wrong);
}

#[sqlx::test(migrations = "./migrations")]
async fn ten_open_codes_at_most(db: PgPool) {
    let app = app(&db);
    let (an, binh) = (person(&db, "lan").await, person(&db, "binh").await);
    let theirs = new_code(&app, binh).await;
    for _ in 0..9 {
        new_code(&app, an).await;
    }
    let token = token(an);
    let make = || send(&app, "POST", "/api/v1/invites", Some(&token), None);
    let mut statuses = [make().await.0, make().await.0];
    statuses.sort();
    assert_eq!(statuses, [OK, StatusCode::CONFLICT]);
    assert_eq!(make().await.1["fields"], json!([{ "field": "code", "reason": "limit" }]));
    assert_eq!(call(&app, an, "DELETE", "/invites").await.0, StatusCode::NO_CONTENT);
    assert_eq!(count(&db, "SELECT count(*) FROM friend_invites").await, 1);
    new_code(&app, an).await;
    assert_eq!(enter(&app, an, &theirs).await.0, OK);
}

#[sqlx::test(migrations = "./migrations")]
async fn simultaneous_actions_leave_one_clear_state(db: PgPool) {
    for round in 0..20 {
        // A new router for each round, so that the limits do not interfere.
        let app = app(&db);
        let (an, binh) =
            (person(&db, &format!("an{round}")).await, person(&db, &format!("binh{round}")).await);
        let (ask_binh, ask_an) = (format!("/friend-requests/{binh}"), format!("/friend-requests/{an}"));
        let (a, b, c) = tokio::join!(
            call(&app, an, "POST", &ask_binh),
            call(&app, binh, "POST", &ask_an),
            call(&app, an, "POST", &ask_binh)
        );
        assert_eq!((a.0, b.0, c.0), (OK, OK, OK));
        assert_eq!(
            (kind(&app, an, binh).await, kind(&app, binh, an).await),
            ("FRIEND".into(), "FRIEND".into())
        );

        // The block wins against an accept, whatever the order.
        let chi = person(&db, &format!("chi{round}")).await;
        relate(&db, chi, an, "PENDING").await;
        let (accept, block_an) = (format!("/friend-requests/{chi}/accept"), format!("/blocks/{an}"));
        let (accepted, blocked) =
            tokio::join!(call(&app, an, "POST", &accept), call(&app, chi, "PUT", &block_an));
        assert!([OK, NOT_FOUND].contains(&accepted.0));
        assert_eq!(blocked.1["kind"], "BLOCKED");
        assert_eq!((kind(&app, an, chi).await, kind(&app, chi, an).await), ("404".into(), "404".into()));

        // Either the friendship or the cancellation, never both.
        let dung = person(&db, &format!("dung{round}")).await;
        relate(&db, dung, an, "PENDING").await;
        let (accept, cancel) = (format!("/friend-requests/{dung}/accept"), format!("/friend-requests/{an}"));
        let (accepted, _) =
            tokio::join!(call(&app, an, "POST", &accept), call(&app, dung, "DELETE", &cancel));
        let expected = if accepted.0 == OK { "FRIEND" } else { "NONE" };
        assert_eq!(
            (kind(&app, an, dung).await, kind(&app, dung, an).await),
            (expected.into(), expected.into())
        );

        // One code, two people.
        let (x, y) = (person(&db, &format!("x_{round}")).await, person(&db, &format!("y_{round}")).await);
        let code = new_code(&app, an).await;
        let (first, second) = tokio::join!(enter(&app, x, &code), enter(&app, y, &code));
        let mut statuses = [first.0, second.0];
        statuses.sort();
        assert_eq!(statuses, [OK, NOT_FOUND]);

        // One person, twice at once.
        let code = new_code(&app, an).await;
        let z = person(&db, &format!("z_{round}")).await;
        let (first, second) = tokio::join!(enter(&app, z, &code), enter(&app, z, &code));
        assert_eq!((first.0, &first), (OK, &second));
    }
    assert_eq!(
        count(
            &db,
            "SELECT count(*) FROM friendships f JOIN blocked_users b ON is_blocked(f.user_low, f.user_high)"
        )
        .await,
        0
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn limits_answer_with_a_waiting_time(db: PgPool) {
    let app = app(&db);
    let me = person(&db, "viewer").await;
    let other = person(&db, "other").await;
    let nobody = Uuid::new_v4();
    let request = |who: Uuid, method: &str, path: &str| {
        let request = Request::builder().method(method).uri(format!("/api/v1{path}"));
        let request = request.header("authorization", format!("Bearer {}", token(who)));
        app.clone().oneshot(request.body(Body::empty()).unwrap())
    };
    for (uses, method, path) in [
        (30, "GET", "/users?query=other".to_owned()),
        (20, "POST", format!("/friend-requests/{nobody}")),
        (10, "POST", "/invites/accept".to_owned()),
        (20, "POST", "/invites".to_owned()),
    ] {
        for _ in 0..uses {
            assert_ne!(request(me, method, &path).await.unwrap().status(), StatusCode::TOO_MANY_REQUESTS);
        }
        let refused = request(me, method, &path).await.unwrap();
        assert_eq!(refused.status(), StatusCode::TOO_MANY_REQUESTS, "{path}");
        let wait: u64 = refused.headers()["retry-after"].to_str().unwrap().parse().unwrap();
        assert!((1..=86401).contains(&wait), "{path} {wait}");
        assert_ne!(request(other, method, &path).await.unwrap().status(), StatusCode::TOO_MANY_REQUESTS);
    }
    // Writes are counted by the extractor: 53 so far.
    let mut allowed = 0;
    while request(me, "DELETE", "/invites").await.unwrap().status() == StatusCode::NO_CONTENT {
        allowed += 1;
    }
    assert_eq!(allowed, 120 - 53);
    // Reading still works.
    assert_eq!(request(me, "GET", "/people?filter=SENT").await.unwrap().status(), OK);
}
