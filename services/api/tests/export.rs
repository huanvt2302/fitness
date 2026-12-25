//! Needs the services in `compose.test.yml`. Each test gets its own empty database.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use axum::{Router, http::StatusCode};
use common::*;
use fitness_api::account::erase;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

async fn part(app: &Router, who: Uuid, query: &str) -> Value {
    let (status, body) =
        send(app, "GET", &format!("/api/v1/me/export?part={query}"), Some(&token(who)), None).await;
    assert_eq!(status, 200, "{body}");
    body
}

async fn run(db: &PgPool, sql: &str, ids: &[Uuid]) {
    let mut query = sqlx::query(sqlx::AssertSqlSafe(sql.to_owned()));
    for id in ids {
        query = query.bind(id);
    }
    query.execute(db).await.unwrap();
}

#[sqlx::test(migrations = "./migrations")]
async fn each_part_holds_only_own_rows(db: PgPool) {
    let app = app(&db);
    let (me, author) = (person(&db, "myself").await, person(&db, "author").await);
    relate(&db, me, author, "ACCEPTED").await;
    let (shown, hidden) = (Uuid::from_u128(1), Uuid::from_u128(2));
    for (post, visibility) in [(shown, "FRIENDS"), (hidden, "ONLY_ME")] {
        let sql = format!("INSERT INTO posts (id, author_id, visibility) VALUES ($1, $2, '{visibility}')");
        run(&db, &sql, &[post, author]).await;
        for (who, words) in [(me, "mine"), (author, "theirs")] {
            let sql = format!(
                "INSERT INTO comments (id, post_id, author_id, body, created_at, removed_by_moderation_at)
                 VALUES (gen_random_uuid(), $1, $2, '{words}', to_timestamp(5), now())"
            );
            run(&db, &sql, &[post, who]).await;
            run(&db, "INSERT INTO reactions (post_id, user_id, kind) VALUES ($1, $2, 'FIRE')", &[post, who])
                .await;
            run(&db, "INSERT INTO hidden_posts (post_id, user_id) VALUES ($1, $2)", &[post, who]).await;
            let sql = format!(
                "INSERT INTO content_reports (target_id, reporter_id, target_kind, reason, details, status) VALUES ($1, $2, 'POST', 'SPAM', '{words}', 'ACTIONED')"
            );
            run(&db, &sql, &[post, who]).await;
        }
    }
    let posts = |body: &Value| {
        let mut ids: Vec<Value> =
            body["items"].as_array().unwrap().iter().map(|i| i["postId"].clone()).collect();
        ids.sort_by_key(ToString::to_string);
        ids
    };
    let comments = part(&app, me, "COMMENTS").await;
    assert_eq!(posts(&comments), [json!(shown), Value::Null], "the hidden post is not named");
    assert!(
        comments["items"].as_array().unwrap().iter().all(|i| i["text"] == "mine" && i["createdAtMs"] == 5000)
    );
    let reactions = part(&app, me, "REACTIONS").await;
    assert_eq!((posts(&reactions).len(), &reactions["items"][0]["value"]), (2, &json!("FIRE")));
    // A hidden post is one that the person chose not to see, so its ID follows the same rule as everywhere.
    assert_eq!(posts(&part(&app, me, "HIDDEN_POSTS").await).len(), 2);
    let reports = part(&app, me, "REPORTS").await;
    assert_eq!(posts(&reports), [Value::Null, Value::Null]);
    assert!(!reports.to_string().contains("ACTIONED") && !reports.to_string().contains("theirs"));
    let account = part(&app, me, "ACCOUNT").await;
    let mut events: Vec<&str> =
        account["items"].as_array().unwrap().iter().map(|i| i["value"].as_str().unwrap()).collect();
    events.sort_unstable();
    assert_eq!(events, ["ADULT_CONFIRMED", "CREATED", "TERMS_ACCEPTED test"]);
    for bad in ["OTHER", "", "COMMENTS&cursor=x"] {
        let answer =
            send(&app, "GET", &format!("/api/v1/me/export?part={bad}"), Some(&token(me)), None).await;
        assert_eq!(answer.0, StatusCode::BAD_REQUEST, "{bad}");
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn pages_hold_every_row_once(db: PgPool) {
    let app = app(&db);
    let me = person(&db, "myself").await;
    run(&db, "INSERT INTO posts (id, author_id, visibility) VALUES ($1, $1, 'ONLY_ME')", &[me]).await;
    run(
        &db,
        "INSERT INTO comments (id, post_id, author_id, body, created_at)
         SELECT gen_random_uuid(), $1, $1, n::text, to_timestamp(n / 7) FROM generate_series(1, 120) n",
        &[me],
    )
    .await;
    let (mut seen, mut times, mut query, mut pages) = (Vec::new(), Vec::new(), "COMMENTS".to_owned(), 0);
    loop {
        let page = part(&app, me, &query).await;
        for item in page["items"].as_array().unwrap() {
            seen.push(item["text"].as_str().unwrap().parse::<i32>().unwrap());
            times.push(item["createdAtMs"].as_i64().unwrap());
        }
        pages += 1;
        let Some(cursor) = page["nextCursor"].as_str() else { break };
        query = format!("COMMENTS&cursor={cursor}");
    }
    assert!(times.is_sorted(), "oldest first");
    seen.sort_unstable();
    assert_eq!((seen, pages), ((1..=120).collect(), 3));
}

#[sqlx::test(migrations = "./migrations")]
async fn the_operator_can_accept_a_deletion(db: PgPool) {
    let app = app(&db);
    let me = person(&db, "myself").await;
    assert!(erase(&db, me).await.unwrap());
    assert!(!erase(&db, me).await.unwrap(), "a repeat is harmless");
    assert_eq!(send(&app, "GET", "/api/v1/me", Some(&token(me)), None).await.0, 409);
    assert!(erase(&db, Uuid::new_v4()).await.unwrap(), "a sign-in without a profile");
    let jobs: i64 = sqlx::query_scalar("SELECT count(*) FROM jobs WHERE kind = 'ERASE_ACCOUNT'")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(jobs, 2);
}
