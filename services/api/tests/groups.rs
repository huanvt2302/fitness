//! Groups and the posts in them. Who sees what is in `matrix.rs`. Each test gets its own empty database.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use axum::Router;
use common::*;
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

type Request = (Uuid, &'static str, String, Option<Value>);

async fn status(app: &Router, who: Uuid, method: &str, path: &str) -> u16 {
    ask(app, who, method, path, None).await.0.as_u16()
}

async fn run(db: &PgPool, sql: &'static str) {
    sqlx::raw_sql(sql).execute(db).await.unwrap();
}

async fn count(db: &PgPool, sql: &'static str) -> i64 {
    sqlx::query_scalar(sql).fetch_one(db).await.unwrap()
}

/// Sends all requests at the same moment and gives the answers in the same order.
async fn at_once(app: &Router, requests: Vec<Request>) -> Vec<(axum::http::StatusCode, Value)> {
    let running: Vec<_> = requests
        .into_iter()
        .map(|(who, method, path, body)| {
            let app = app.clone();
            tokio::spawn(async move { ask(&app, who, method, &path, body).await })
        })
        .collect();
    let mut answers = Vec::new();
    for task in running {
        answers.push(task.await.unwrap());
    }
    answers
}

async fn picture(db: &PgPool, owner: Uuid) -> Uuid {
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO post_media (id, owner_id, object_key, status, content_type, width, height)
         VALUES ($1, $2, 'media/' || $1, 'READY', 'image/jpeg', 4, 3)",
    )
    .bind(id)
    .bind(owner)
    .execute(db)
    .await
    .unwrap();
    id
}

async fn new_post(app: &Router, db: &PgPool, author: Uuid, group: Uuid) -> Uuid {
    let id = Uuid::new_v4();
    let body = json!({ "id": id, "mediaIds": [picture(db, author).await], "visibility": "SELECTED_GROUP", "groupId": group });
    let answer = ask(app, author, "POST", "/posts", Some(body)).await;
    assert_eq!(answer.0, 201, "{answer:?}");
    id
}

fn names(list: &Value) -> Vec<&str> {
    list.as_array().unwrap().iter().map(|p| p["user"]["username"].as_str().unwrap()).collect()
}

#[sqlx::test(migrations = "./migrations")]
async fn a_group_is_created_once_and_named_by_its_owner(db: PgPool) {
    let app = app(&db);
    let (me, other) = (person(&db, "owner").await, person(&db, "other").await);
    let id = Uuid::new_v4();
    let body = |id: Uuid, name: &str| Some(json!({ "id": id, "name": name }));
    for wrong in ["", "  ", "a\u{7}b", &"x".repeat(200)] {
        let answer = ask(&app, me, "POST", "/groups", body(id, wrong)).await;
        assert_eq!(answer.0, 422, "{wrong:?}");
        assert!(reason(&answer).1.starts_with("name/"), "{answer:?}");
    }
    let first = ask(&app, me, "POST", "/groups", body(id, " Chạy sáng ")).await;
    assert_eq!(
        (first.0.as_u16(), &first.1["name"], &first.1["isOwner"]),
        (201, &json!("Chạy sáng"), &json!(true))
    );
    assert_eq!(names(&first.1["members"]), ["owner"]);
    assert_eq!(ask(&app, me, "POST", "/groups", body(id, "Again")).await, first, "a repeat");
    let taken = ask(&app, other, "POST", "/groups", body(id, "Mine")).await;
    assert_eq!((taken.0.as_u16(), taken.1.get("fields")), (409, None));
    let renamed = ask(&app, me, "PATCH", &format!("/groups/{id}"), Some(json!({ "name": "Evening" }))).await;
    assert_eq!(renamed.1["name"], "Evening");

    // An ID that a post still names would open that post to new people.
    new_post(&app, &db, me, id).await;
    assert_eq!(status(&app, me, "DELETE", &format!("/groups/{id}")).await, 204);
    for who in [me, other] {
        assert_eq!(ask(&app, who, "POST", "/groups", body(id, "Back")).await.0, 409);
    }
    assert_eq!(count(&db, "SELECT count(*) FROM groups").await, 0);
}

#[sqlx::test(migrations = "./migrations")]
async fn limits_of_groups_hold_also_at_the_same_time(db: PgPool) {
    let app = app(&db);
    let (me, other) = (person(&db, "owner").await, person(&db, "other").await);
    relate(&db, me, other, "ACCEPTED").await;
    let requests = (0..8)
        .map(|_| (me, "POST", "/groups".to_owned(), Some(json!({ "id": Uuid::new_v4(), "name": "Group" }))));
    let answers: Vec<_> = at_once(&app, requests.collect()).await.iter().map(reason).collect();
    assert_eq!(answers.iter().filter(|a| a.0 == 201).count(), 5, "{answers:?}");
    assert!(answers.iter().filter(|a| a.0 != 201).all(|a| *a == (409, "group/limit".into())), "{answers:?}");

    // Someone in 20 groups can join no other, and can be invited all the same.
    for _ in 0..20 {
        let owner = person(&db, &format!("o{}", &Uuid::new_v4().simple().to_string()[..10])).await;
        group_of(&db, owner, &[other]).await;
    }
    let group: Uuid = sqlx::query_scalar("SELECT id FROM groups WHERE owner_id = $1 LIMIT 1")
        .bind(me)
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(status(&app, me, "PUT", &format!("/groups/{group}/members/{other}")).await, 200);
    let full = ask(&app, other, "POST", &format!("/groups/{group}/accept"), None).await;
    assert_eq!(reason(&full), (409, "groups/limit".into()));

    // 30 people, with those who declined, because the owner sees them as invited.
    for n in 0..29 {
        let friend = person(&db, &format!("friend{n}")).await;
        relate(&db, me, friend, "ACCEPTED").await;
        let answer = ask(&app, me, "PUT", &format!("/groups/{group}/members/{friend}"), None).await;
        if n < 28 {
            assert_eq!(answer.0, 200, "{n} {answer:?}");
            let choice = if n % 2 == 0 { "accept" } else { "decline" };
            assert!(status(&app, friend, "POST", &format!("/groups/{group}/{choice}")).await < 300);
        } else {
            assert_eq!(reason(&answer), (409, "members/limit".into()));
        }
    }
}

/// The owner cannot tell a declined invitation from an open one, and the person is not asked again (G2).
#[sqlx::test(migrations = "./migrations")]
async fn declining_an_invitation_stays_private(db: PgPool) {
    let app = app(&db);
    let (me, silent, no) =
        (person(&db, "owner").await, person(&db, "asked_a").await, person(&db, "asked_b").await);
    for friend in [silent, no] {
        relate(&db, me, friend, "ACCEPTED").await;
    }
    let group = group_of(&db, me, &[]).await;
    let member = |who: Uuid| format!("/groups/{group}/members/{who}");
    for friend in [silent, no] {
        ask(&app, me, "PUT", &member(friend), None).await;
    }
    assert_eq!(status(&app, no, "POST", &format!("/groups/{group}/decline")).await, 204);
    assert_eq!(told(&app, no).await, [""; 0], "a declined invitation is gone from the list");
    let started: Vec<String> =
        sqlx::query_scalar("SELECT created_at::text FROM group_members ORDER BY user_id")
            .fetch_all(&db)
            .await
            .unwrap();

    for method in ["GET", "PUT", "DELETE", "DELETE", "PUT", "PUT", "DELETE", "PUT"] {
        let mut views = Vec::new();
        for friend in [silent, no] {
            let path = if method == "GET" { format!("/groups/{group}") } else { member(friend) };
            views.push(ask(&app, me, method, &path, None).await.0);
        }
        assert_eq!(views[0], views[1]);
        let view = ask(&app, me, "GET", &format!("/groups/{group}"), None).await.1;
        let expected: &[&str] = if method == "DELETE" { &[] } else { &["asked_a", "asked_b"] };
        assert_eq!(names(&view["invited"]), expected, "after {method}");
        assert_eq!(told(&app, no).await, [""; 0], "after {method}");
    }
    let mine = ask(&app, no, "GET", "/groups", None).await.1;
    assert_eq!((mine["invites"].as_array().unwrap().len(), &mine["declined"][0]["id"]), (0, &json!(group)));
    assert_eq!(told(&app, silent).await, ["GROUP_INVITE"]);
    // Asking again does not make the silence longer.
    let after: Vec<String> =
        sqlx::query_scalar("SELECT created_at::text FROM group_members WHERE status = 'DECLINED'")
            .fetch_all(&db)
            .await
            .unwrap();
    assert!(started.contains(&after[0]));

    // A wrong tap can be corrected.
    assert_eq!(status(&app, no, "POST", &format!("/groups/{group}/accept")).await, 200);
    assert_eq!(told(&app, me).await, ["GROUP_JOINED"]);
    // Once friends no more, the open invitation ends, and the member stays.
    for friend in [silent, no] {
        assert_eq!(status(&app, me, "DELETE", &format!("/friends/{friend}")).await, 200);
    }
    let view = ask(&app, me, "GET", &format!("/groups/{group}"), None).await.1;
    assert_eq!((names(&view["members"]), names(&view["invited"])), (vec!["asked_b", "owner"], vec![]));
    assert_eq!(status(&app, silent, "POST", &format!("/groups/{group}/accept")).await, 404);
    assert_eq!(status(&app, me, "PUT", &member(silent)).await, 404, "not a friend");
}

#[sqlx::test(migrations = "./migrations")]
async fn a_group_can_be_handed_over(db: PgPool) {
    let app = app(&db);
    let (me, next, apart, asked) = (
        person(&db, "owner").await,
        person(&db, "next").await,
        person(&db, "apart").await,
        person(&db, "asked").await,
    );
    relate(&db, me, asked, "ACCEPTED").await;
    let group = group_of(&db, me, &[next, apart]).await;
    ask(&app, me, "PUT", &format!("/groups/{group}/members/{asked}"), None).await;
    block(&db, apart, next).await;
    let post = new_post(&app, &db, apart, group).await;
    let give = |to: Uuid| format!("/groups/{group}/owner/{to}");
    assert_eq!(status(&app, me, "POST", &give(asked)).await, 404, "only invited");
    assert_eq!(status(&app, me, "POST", &give(me)).await, 200, "nothing to do");
    assert_eq!(
        reason(&ask(&app, me, "DELETE", &format!("/groups/{group}/membership"), None).await).1,
        "group/owner"
    );
    for _ in 0..5 {
        group_of(&db, next, &[]).await;
    }
    assert_eq!(reason(&ask(&app, me, "POST", &give(next), None).await), (409, "userId/cannotOwn".into()));
    run(&db, "DELETE FROM groups WHERE id = (SELECT id FROM groups WHERE owner_id = (SELECT id FROM profiles WHERE username = 'next') LIMIT 1)").await;

    let given = ask(&app, me, "POST", &give(next), None).await;
    assert_eq!(
        (given.0.as_u16(), &given.1["owner"]["username"], &given.1["isOwner"]),
        (200, &json!("next"), &json!(false))
    );
    assert_eq!(names(&given.1["members"]), ["next", "owner"], "who is in a block with the new owner left");
    assert_eq!(count(&db, "SELECT count(*) FROM group_members WHERE status <> 'JOINED'").await, 0);
    assert_eq!(told(&app, next).await, ["GROUP_OWNER"]);
    assert_eq!(ask(&app, apart, "GET", &format!("/posts/{post}"), None).await.1["visibility"], "ONLY_ME");
    assert_eq!(status(&app, me, "DELETE", &format!("/groups/{group}/membership")).await, 204);
    assert_eq!(status(&app, me, "DELETE", &format!("/groups/{group}/membership")).await, 204, "again");
}

#[sqlx::test(migrations = "./migrations")]
async fn a_post_for_a_group_stays_with_that_group(db: PgPool) {
    let app = app(&db);
    let (me, friend, member) =
        (person(&db, "author").await, person(&db, "friend").await, person(&db, "member").await);
    relate(&db, me, friend, "ACCEPTED").await;
    let group = group_of(&db, member, &[me]).await;
    let foreign = group_of(&db, friend, &[]).await;
    let media = picture(&db, me).await;
    let id = Uuid::new_v4();
    let body = |visibility: &str, group: Option<Uuid>| {
        Some(json!({ "id": id, "mediaIds": [media], "visibility": visibility, "groupId": group }))
    };
    for (visibility, group, expected) in [
        ("SELECTED_GROUP", None, "groupId/required"),
        ("FRIENDS", Some(group), "groupId/invalid"),
        ("ONLY_ME", Some(group), "groupId/invalid"),
        ("SELECTED_GROUP", Some(foreign), "groupId/notMember"),
        ("SELECTED_GROUP", Some(Uuid::new_v4()), "groupId/notMember"),
    ] {
        let answer = ask(&app, me, "POST", "/posts", body(visibility, group)).await;
        assert_eq!(reason(&answer), (422, expected.into()));
    }
    assert_eq!(count(&db, "SELECT count(*) FROM posts").await, 0);
    let first = ask(&app, me, "POST", "/posts", body("SELECTED_GROUP", Some(group))).await;
    assert_eq!((first.0.as_u16(), &first.1["group"]["name"]), (201, &json!("Runners")));
    assert_eq!(told(&app, member).await, ["GROUP_POST"]);

    let path = format!("/posts/{id}");
    let change = async |visibility: &str, revision: i64| {
        let body = json!({ "visibility": visibility, "privacyRevision": revision });
        reason(&ask(&app, me, "PATCH", &path, Some(body)).await)
    };
    for wrong in ["FRIENDS", "CLOSE_FRIENDS"] {
        assert_eq!(change(wrong, 1).await, (422, "visibility/groupFixed".into()));
    }
    assert_eq!(change("ONLY_ME", 1).await.0, 200);
    assert_eq!(status(&app, member, "GET", &path).await, 404);
    assert_eq!(change("SELECTED_GROUP", 1).await.0, 409, "wider with an old revision");
    assert_eq!(change("SELECTED_GROUP", 2).await.0, 200);
    assert_eq!(status(&app, member, "GET", &path).await, 200);
    // An ordinary post never becomes one for a group.
    let own = Uuid::new_v4();
    let ordinary = json!({ "id": own, "mediaIds": [picture(&db, me).await], "visibility": "FRIENDS" });
    ask(&app, me, "POST", "/posts", Some(ordinary)).await;
    let body = json!({ "visibility": "SELECTED_GROUP", "privacyRevision": 1 });
    let answer = ask(&app, me, "PATCH", &format!("/posts/{own}"), Some(body)).await;
    assert_eq!(reason(&answer), (422, "visibility/groupFixed".into()));

    // After leaving, a repeated request still gets the stored post, and the way back is closed.
    ask(&app, me, "DELETE", &format!("/groups/{group}/membership"), None).await;
    let again = ask(&app, me, "POST", "/posts", self::json_post(id, media, group)).await;
    assert_eq!((again.0.as_u16(), &again.1["visibility"]), (201, &json!("ONLY_ME")), "{again:?}");
    let revision = again.1["privacyRevision"].as_i64().unwrap();
    assert_eq!(change("SELECTED_GROUP", revision).await, (422, "groupId/notMember".into()));
    let setting = Some(json!({ "defaultVisibility": "SELECTED_GROUP", "privacyRevision": 1 }));
    assert_eq!(reason(&ask(&app, me, "PATCH", "/me", setting).await).1, "defaultVisibility/invalid");
}

fn json_post(id: Uuid, media: Uuid, group: Uuid) -> Option<Value> {
    Some(json!({ "id": id, "mediaIds": [media], "visibility": "SELECTED_GROUP", "groupId": group }))
}

/// Leaving and posting at the same moment never leaves a visible post of someone who is not in the group.
#[sqlx::test(migrations = "./migrations")]
async fn leaving_and_posting_cannot_cross(db: PgPool) {
    let app = app(&db);
    let (me, member) = (person(&db, "author").await, person(&db, "member").await);
    for _ in 0..12 {
        let group = group_of(&db, member, &[me]).await;
        let (id, media) = (Uuid::new_v4(), picture(&db, me).await);
        let leave = format!("/groups/{group}/membership");
        let (posted, left) = tokio::join!(
            ask(&app, me, "POST", "/posts", json_post(id, media, group)),
            ask(&app, me, "DELETE", &leave, None),
        );
        assert_eq!(left.0, 204);
        assert!([201, 422].contains(&posted.0.as_u16()), "{posted:?}");
        assert_eq!(status(&app, member, "GET", &format!("/posts/{id}")).await, 404);
        run(&db, "DELETE FROM groups").await;
    }
    assert_eq!(count(&db, "SELECT count(*) FROM posts WHERE visibility <> 'ONLY_ME'").await, 0);
}

/// Changes that lock several people and groups end, and do not stop each other.
#[sqlx::test(migrations = "./migrations")]
async fn simultaneous_changes_of_a_group_end_well(db: PgPool) {
    let app = app(&db);
    let mut people = Vec::new();
    for n in 0..4 {
        people.push(person(&db, &format!("person{n}")).await);
    }
    for a in 0..4 {
        for b in a + 1..4 {
            relate(&db, people[a], people[b], "ACCEPTED").await;
        }
    }
    for _ in 0..6 {
        let one = group_of(&db, people[0], &people[1..]).await;
        let two = group_of(&db, people[1], &[people[0], people[2], people[3]]).await;
        let requests = [
            (0, "POST", format!("/groups/{one}/owner/{}", people[1])),
            (1, "POST", format!("/groups/{two}/owner/{}", people[0])),
            (0, "PUT", format!("/blocks/{}", people[1])),
            (1, "PUT", format!("/blocks/{}", people[0])),
            (2, "PUT", format!("/blocks/{}", people[3])),
            (3, "DELETE", format!("/groups/{one}/membership")),
            (2, "DELETE", format!("/groups/{two}/membership")),
            (0, "DELETE", format!("/groups/{one}")),
        ];
        let requests: Vec<_> =
            requests.into_iter().map(|(who, method, path)| (people[who], method, path, None)).collect();
        let answers = at_once(&app, requests.clone()).await;
        for (request, answer) in requests.iter().zip(&answers) {
            assert!(answer.0.as_u16() < 500, "{request:?} {answer:?}");
        }
        let both = "SELECT count(*) FROM group_members a JOIN group_members b USING (group_id)
            JOIN groups g ON g.id = a.group_id WHERE g.owner_id = a.user_id AND is_blocked(a.user_id, b.user_id)";
        assert_eq!(count(&db, both).await, 0, "nobody is in a group of someone in a block with them");
        run(&db, "DELETE FROM groups; DELETE FROM blocked_users").await;
    }
}

/// `Post` as the app of Phase 1 reads it.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(dead_code)]
struct OldPost {
    id: Uuid,
    author: Value,
    caption: Option<String>,
    visibility: Option<OldVisibility>,
    media: Vec<Value>,
    published_at_ms: i64,
    reactions: Vec<Value>,
    my_reaction: Option<Value>,
    comment_count: i64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
enum OldVisibility {
    OnlyMe,
    CloseFriends,
    Friends,
}

#[sqlx::test(migrations = "./migrations")]
async fn the_installed_app_can_read_every_answer_with_posts(db: PgPool) {
    let app = app(&db);
    let (me, member) = (person(&db, "author").await, person(&db, "member").await);
    let group = group_of(&db, me, &[member]).await;
    let post = new_post(&app, &db, me, group).await;
    for who in [me, member] {
        let one = ask(&app, who, "GET", &format!("/posts/{post}"), None).await.1;
        assert!(!one.to_string().contains("SELECTED_GROUP"), "{one}");
        serde_json::from_value::<OldPost>(one).unwrap();
        for path in ["/feed".to_owned(), format!("/users/{me}/posts"), format!("/groups/{group}/posts")] {
            let page = ask(&app, who, "GET", &path, None).await.1;
            assert!(!page.to_string().contains("SELECTED_GROUP"), "{page}");
            serde_json::from_value::<Vec<OldPost>>(page["items"].clone()).unwrap();
        }
    }
    let narrower = json!({ "visibility": "ONLY_ME", "privacyRevision": 1 });
    let changed = ask(&app, me, "PATCH", &format!("/posts/{post}"), Some(narrower)).await.1;
    assert!(matches!(
        serde_json::from_value::<OldPost>(changed).unwrap().visibility,
        Some(OldVisibility::OnlyMe)
    ));
}

/// Words of someone who left go with them, and return with them.
#[sqlx::test(migrations = "./migrations")]
async fn words_below_a_group_post_follow_the_membership(db: PgPool) {
    let app = app(&db);
    let (me, member) = (person(&db, "author").await, person(&db, "member").await);
    relate(&db, me, member, "ACCEPTED").await;
    let group = group_of(&db, me, &[member]).await;
    let post = new_post(&app, &db, me, group).await;
    let body = json!({ "id": Uuid::new_v4(), "body": "Well done" });
    assert_eq!(ask(&app, member, "POST", &format!("/posts/{post}/comments"), Some(body)).await.0, 201);
    for kind in ["FIRE", "CLAP"] {
        let body = json!({ "kind": kind });
        let answer = ask(&app, member, "PUT", &format!("/posts/{post}/reaction"), Some(body)).await;
        assert!(answer.0 == 200 || kind == "CLAP", "{answer:?}");
    }
    assert_eq!(told(&app, me).await, ["POST_REACTION", "POST_COMMENT"]);
    let seen = async || {
        let post = ask(&app, me, "GET", &format!("/posts/{post}"), None).await.1;
        (post["commentCount"].clone(), post["reactions"].as_array().unwrap().len())
    };
    assert_eq!(seen().await, (json!(1), 1));
    ask(&app, member, "DELETE", &format!("/groups/{group}/membership"), None).await;
    assert_eq!((seen().await, told(&app, me).await.len()), ((json!(0), 0), 0));
    ask(&app, me, "PUT", &format!("/groups/{group}/members/{member}"), None).await;
    ask(&app, member, "POST", &format!("/groups/{group}/accept"), None).await;
    assert_eq!(seen().await, (json!(1), 1));
}

#[sqlx::test(migrations = "./migrations")]
async fn posts_of_a_group_come_in_pages(db: PgPool) {
    let app = app(&db);
    let (me, member) = (person(&db, "author").await, person(&db, "member").await);
    let group = group_of(&db, me, &[member]).await;
    let mut posts = Vec::new();
    for _ in 0..5 {
        posts.push(new_post(&app, &db, me, group).await);
    }
    ask(&app, member, "PUT", &format!("/posts/{}/hidden", posts[2]), None).await;
    let (mut found, mut cursor) = (Vec::new(), String::new());
    loop {
        let page = ask(&app, member, "GET", &format!("/groups/{group}/posts?limit=2{cursor}"), None).await.1;
        for item in page["items"].as_array().unwrap() {
            found.push(item["id"].as_str().unwrap().parse::<Uuid>().unwrap());
        }
        let Some(next) = page["nextCursor"].as_str() else { break };
        cursor = format!("&cursor={next}");
    }
    posts.remove(2);
    posts.reverse();
    assert_eq!(found, posts);
}
