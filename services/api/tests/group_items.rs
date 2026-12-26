//! Challenges, events and notifications, and what the operator and the clean-up do with groups.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::sync::Arc;

use axum::{Router, http::StatusCode};
use common::*;
use fitness_api::{
    App,
    auth::Verifier,
    jobs::{Worker, reapply_deletions},
    reports,
};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

type Answer = (StatusCode, Value);

fn day(offset: i64) -> String {
    let at = jiff::Timestamp::from_second(now() + offset * 86400).unwrap();
    jiff::tz::TimeZone::UTC.to_datetime(at).date().to_string()
}

fn goal(id: Uuid, kind: &str, target: u32, start: i64, end: i64) -> Option<Value> {
    Some(
        json!({ "id": id, "title": "Goal", "kind": kind, "target": target, "startDate": day(start), "endDate": day(end) }),
    )
}

async fn run(db: &PgPool, sql: &'static str) {
    sqlx::raw_sql(sql).execute(db).await.unwrap();
}

async fn count(db: &PgPool, sql: &'static str) -> i64 {
    sqlx::query_scalar(sql).fetch_one(db).await.unwrap()
}

struct Three {
    app: Router,
    db: PgPool,
    owner: Uuid,
    binh: Uuid,
    chi: Uuid,
    group: Uuid,
}

impl Three {
    async fn new(db: PgPool) -> Self {
        let (owner, binh, chi) =
            (person(&db, "owner").await, person(&db, "binh").await, person(&db, "chi").await);
        let group = group_of(&db, owner, &[binh, chi]).await;
        Self { app: app(&db), db, owner, binh, chi, group }
    }

    async fn ask(&self, who: Uuid, method: &str, path: String, body: Option<Value>) -> Answer {
        ask(&self.app, who, method, &path, body).await
    }

    async fn new_goal(&self, who: Uuid, body: Option<Value>) -> Answer {
        self.ask(who, "POST", format!("/groups/{}/challenges", self.group), body).await
    }

    async fn new_event(&self, who: Uuid, id: Uuid, place: &str, in_hours: i64) -> Answer {
        let body =
            json!({ "id": id, "title": "Run", "place": place, "note": null, "startsAtMs": hours(in_hours) });
        self.ask(who, "POST", format!("/groups/{}/events", self.group), Some(body)).await
    }

    async fn view(&self, who: Uuid) -> Value {
        self.ask(who, "GET", format!("/groups/{}", self.group), None).await.1
    }

    async fn told(&self, who: Uuid) -> Vec<String> {
        told(&self.app, who).await
    }
}

fn hours(hours: i64) -> i64 {
    (now() + hours * 3600) * 1000
}

#[sqlx::test(migrations = "./migrations")]
async fn a_challenge_holds_one_number_for_each_person(db: PgPool) {
    let g = Three::new(db).await;
    let id = Uuid::new_v4();
    for (body, expected) in [
        (goal(id, "WORKOUTS", 0, 0, 6), "target/outOfRange"),
        (goal(id, "WORKOUTS", 201, 0, 6), "target/outOfRange"),
        (goal(id, "RUN_DISTANCE", 2_000_001, 0, 6), "target/outOfRange"),
        (goal(id, "WORKOUTS", 4, -2, 6), "startDate/outOfRange"),
        (goal(id, "WORKOUTS", 4, 62, 63), "startDate/outOfRange"),
        (goal(id, "WORKOUTS", 4, 1, 0), "endDate/outOfRange"),
        (goal(id, "WORKOUTS", 4, 0, 92), "endDate/outOfRange"),
    ] {
        assert_eq!(reason(&g.new_goal(g.binh, body.clone()).await), (422, expected.into()), "{body:?}");
    }
    let mut wrong = goal(id, "WORKOUTS", 4, 0, 6).unwrap();
    wrong["startDate"] = json!("tomorrow");
    assert_eq!(reason(&g.new_goal(g.binh, Some(wrong)).await), (422, "startDate/invalid".into()));

    let body = goal(id, "WORKOUTS", 4, 0, 6);
    for _ in 0..2 {
        assert_eq!(g.new_goal(g.binh, body.clone()).await.0, 201, "also when repeated");
    }
    assert_eq!(g.new_goal(g.chi, body).await.0, 409, "someone else's ID");
    for who in [g.owner, g.chi] {
        assert_eq!(g.told(who).await, ["CHALLENGE_NEW"]);
    }
    let path = format!("/challenges/{id}/number");
    for value in [3, 5] {
        let answer = g.ask(g.binh, "PUT", path.clone(), Some(json!({ "value": value }))).await;
        let numbers = &answer.1["challenges"][0]["numbers"];
        assert_eq!((numbers.as_array().unwrap().len(), &numbers[0]["value"]), (1, &json!(value)));
    }
    let too_much = g.ask(g.binh, "PUT", path.clone(), Some(json!({ "value": 1001 }))).await;
    assert_eq!(reason(&too_much), (422, "value/outOfRange".into()));

    // Chi blocks Binh: neither sees the other's things, the owner sees both.
    g.ask(g.chi, "PUT", format!("/blocks/{}", g.binh), None).await;
    let shown = async |who| g.view(who).await["challenges"].as_array().unwrap().len();
    assert_eq!([shown(g.owner).await, shown(g.binh).await, shown(g.chi).await], [1, 1, 0]);

    // Long after the end nobody can share, and everybody can still take back.
    run(&g.db, "UPDATE challenges SET start_date = current_date - 20, end_date = current_date - 6").await;
    let closed = g.ask(g.binh, "PUT", path.clone(), Some(json!({ "value": 1 }))).await;
    assert_eq!(reason(&closed), (409, "challenge/closed".into()));
    for _ in 0..2 {
        assert_eq!(g.ask(g.binh, "DELETE", path.clone(), None).await.0, 200);
    }
    assert_eq!(count(&g.db, "SELECT count(*) FROM challenge_numbers").await, 0);
    for n in 0..6 {
        let answer = g.new_goal(g.owner, goal(Uuid::new_v4(), "ACTIVE_MINUTES", 60, 0, 6)).await;
        assert_eq!(reason(&answer).1, if n < 5 { "-/-" } else { "challenge/limit" });
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn an_event_can_be_changed_until_it_begins(db: PgPool) {
    let g = Three::new(db).await;
    let id = Uuid::new_v4();
    for (hours, right) in [(-1, false), (366 * 24, false), (24, true)] {
        let answer = g.new_event(g.binh, id, "Park", hours).await;
        assert_eq!(reason(&answer).1, if right { "-/-" } else { "startsAt/outOfRange" }, "{hours}");
    }
    for (who, answer) in [(g.owner, "GOING"), (g.chi, "NOT_GOING"), (g.binh, "MAYBE")] {
        let answer =
            g.ask(who, "PUT", format!("/events/{id}/answer"), Some(json!({ "answer": answer }))).await;
        assert_eq!(answer.0, 200);
    }
    let change = async |title: &str, place: Option<&str>, at: i64| {
        let body = json!({ "title": title, "place": place, "note": " ", "startsAtMs": at });
        g.ask(g.binh, "PUT", format!("/events/{id}"), Some(body)).await
    };
    let at = g.view(g.binh).await["events"][0]["startsAtMs"].as_i64().unwrap();
    // A new title is no reason to tell anyone.
    let answer = change("Long run", Some("Park"), at).await;
    assert_eq!(answer.0, 200, "{answer:?}");
    assert_eq!(g.told(g.owner).await, ["EVENT_NEW"]);
    let answer = change("Long run", None, at + 1000).await.1;
    assert_eq!(answer["events"][0]["answers"].as_array().unwrap().len(), 3, "answers stay");
    assert_eq!(answer["events"][0]["note"], Value::Null);
    assert_eq!(g.told(g.owner).await, ["EVENT_CHANGED", "EVENT_NEW"]);
    assert_eq!(g.told(g.chi).await, ["EVENT_NEW"], "does not come");

    run(&g.db, "UPDATE group_events SET starts_at = now() - interval '1 minute'").await;
    assert_eq!(reason(&change("Late", None, at).await), (409, "event/past".into()));
    let late = g.ask(g.chi, "PUT", format!("/events/{id}/answer"), Some(json!({ "answer": "GOING" }))).await;
    assert_eq!(reason(&late), (409, "event/past".into()));
    assert_eq!(g.ask(g.chi, "DELETE", format!("/events/{id}/answer"), None).await.0, 200);
    let begun = g.view(g.binh).await["events"][0].clone();
    assert_eq!((&begun["canChange"], &begun["canDelete"]), (&json!(false), &json!(true)));
    assert_eq!(g.ask(g.binh, "DELETE", format!("/events/{id}"), None).await.0, 200);
    assert!(!g.told(g.owner).await.contains(&"EVENT_CANCELLED".into()), "it had begun");

    // Someone who leaves takes the event along, and those who wanted to come are told.
    let next = Uuid::new_v4();
    g.new_event(g.binh, next, "Lake", 5).await;
    g.ask(g.owner, "PUT", format!("/events/{next}/answer"), Some(json!({ "answer": "MAYBE" }))).await;
    g.ask(g.binh, "DELETE", format!("/groups/{}/membership", g.group), None).await;
    let list = g.ask(g.owner, "GET", "/notifications".into(), None).await.1;
    assert_eq!(
        (&list["items"][0]["kind"], &list["items"][0]["group"]["id"]),
        (&json!("EVENT_CANCELLED"), &json!(g.group))
    );
    for n in 0..21 {
        let answer = g.new_event(g.owner, Uuid::new_v4(), "Hall", 5).await;
        assert_eq!(reason(&answer).1, if n < 20 { "-/-" } else { "event/limit" });
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn notifications_are_counted_until_seen(db: PgPool) {
    let g = Three::new(db).await;
    let stranger = person(&g.db, "stranger").await;
    let unread = async |who| g.ask(who, "GET", "/notifications/unread".into(), None).await.1["count"].clone();
    g.ask(stranger, "POST", format!("/friend-requests/{}", g.owner), None).await;
    g.new_event(g.binh, Uuid::new_v4(), "Park", 24).await;
    assert_eq!(
        (g.told(g.owner).await, unread(g.owner).await),
        (vec!["EVENT_NEW".into(), "FRIEND_REQUEST".into()], json!(2))
    );
    let list = g.ask(g.owner, "GET", "/notifications?limit=1".into(), None).await.1;
    let newest = &list["items"][0];
    assert_eq!(
        (&newest["title"], &newest["isNew"], &newest["group"]["name"]),
        (&json!("Run"), &json!(true), &json!("Runners"))
    );
    let next = list["nextCursor"].as_str().unwrap();
    let rest = g.ask(g.owner, "GET", format!("/notifications?limit=1&cursor={next}"), None).await.1;
    assert_eq!((&rest["items"][0]["kind"], &rest["nextCursor"]), (&json!("FRIEND_REQUEST"), &Value::Null));

    let seen = async |until: i64| {
        let body = json!({ "untilMs": until });
        assert_eq!(g.ask(g.owner, "PUT", "/notifications/seen".into(), Some(body)).await.0, 204);
        unread(g.owner).await
    };
    assert_eq!(seen(rest["items"][0]["createdAtMs"].as_i64().unwrap()).await, json!(1));
    assert_eq!(seen(newest["createdAtMs"].as_i64().unwrap()).await, json!(0));
    assert_eq!(seen(i64::MIN).await, json!(0), "the mark never goes back");
    assert_eq!(seen(i64::MAX).await, json!(0));
    // A mark from the future hides nothing that comes later.
    g.ask(stranger, "DELETE", format!("/friend-requests/{}", g.owner), None).await;
    assert_eq!(g.told(g.owner).await, ["EVENT_NEW"], "the reason is gone");
    g.ask(stranger, "POST", format!("/friend-requests/{}", g.owner), None).await;
    assert_eq!(unread(g.owner).await, json!(1));
    g.ask(g.owner, "POST", format!("/friend-requests/{stranger}/accept"), None).await;
    assert_eq!(g.told(stranger).await, ["FRIEND_ACCEPTED"]);
    g.ask(g.owner, "PUT", format!("/blocks/{stranger}"), None).await;
    assert_eq!((g.told(stranger).await.len(), unread(g.owner).await), (0, json!(0)));
}

fn operator(db: &PgPool) -> App {
    App {
        db: db.clone(),
        store: None,
        verifier: Arc::new(Verifier::refuse_all()),
        limits: Arc::default(),
        turns: Arc::default(),
        contact: None,
        admin_site: None,
        ai: no_ai(),
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn the_operator_can_remove_what_was_reported(db: PgPool) {
    let g = Three::new(db).await;
    let (goal_id, event) = (Uuid::new_v4(), Uuid::new_v4());
    g.new_goal(g.binh, goal(goal_id, "WORKOUTS", 4, 0, 6)).await;
    g.new_event(g.binh, event, "Park", 24).await;
    g.ask(g.owner, "PUT", format!("/events/{event}/answer"), Some(json!({ "answer": "GOING" }))).await;
    for (kind, target, words) in
        [("GROUP", g.group, "Runners"), ("CHALLENGE", goal_id, "Goal"), ("EVENT", event, "Park")]
    {
        let body = json!({ "targetKind": kind, "targetId": target, "reason": "SPAM", "details": null });
        assert_eq!(g.ask(g.chi, "POST", "/reports".into(), Some(body)).await.0, 204);
        let list = reports::run(&operator(&g.db), &["reports".into()]).await.unwrap();
        assert!(list.contains(words) && list.contains(kind), "{list}");
        let report: String = sqlx::query_scalar("SELECT id::text FROM content_reports WHERE status = 'OPEN'")
            .fetch_one(&g.db)
            .await
            .unwrap();
        reports::run(&operator(&g.db), &["resolve".into(), report, "remove".into()]).await.unwrap();
    }
    let view = g.view(g.owner).await;
    assert_eq!([&view["name"], &view["challenges"], &view["events"]], [&Value::Null, &json!([]), &json!([])]);
    assert!(!g.told(g.owner).await.contains(&"EVENT_CANCELLED".into()), "it only disappears");
    let named = g.ask(g.owner, "PATCH", format!("/groups/{}", g.group), Some(json!({ "name": "New" }))).await;
    assert_eq!(named.1["name"], "New");
}

#[sqlx::test(migrations = "./migrations")]
async fn old_things_of_groups_are_removed_at_their_time(db: PgPool) {
    let g = Three::new(db).await;
    // Each pair is just before and just after its limit.
    run(
        &g.db,
        "DELETE FROM group_members WHERE user_id <> (SELECT owner_id FROM groups);
         INSERT INTO group_members (group_id, user_id, status, created_at)
           SELECT g.id, p.id, 'DECLINED', now() - CASE p.username WHEN 'chi' THEN interval '29 days 23 hours'
             ELSE interval '30 days 1 hour' END FROM groups g, profiles p WHERE p.id <> g.owner_id;
         INSERT INTO challenges (id, group_id, creator_id, title, kind, target, start_date, end_date)
           SELECT gen_random_uuid(), id, owner_id, 'Goal', 'WORKOUTS', 4,
             (now() AT TIME ZONE 'UTC')::date - n, (now() AT TIME ZONE 'UTC')::date - n FROM groups, (VALUES (30), (31)) v(n);
         INSERT INTO group_events (id, group_id, creator_id, title, starts_at)
           SELECT gen_random_uuid(), id, owner_id, 'Run', now() - n * interval '1 hour' FROM groups, (VALUES (719), (721)) v(n);
         INSERT INTO notifications (recipient_id, actor_id, kind, target_id, created_at)
           SELECT g.owner_id, p.id, 'GROUP_JOINED', g.id, now() - CASE p.username WHEN 'chi' THEN interval '89 days'
             ELSE interval '91 days' END FROM groups g, profiles p WHERE p.id <> g.owner_id;",
    )
    .await;
    Worker::new(g.db.clone(), None, None, None).tick().await;
    assert_eq!(count(&g.db, "SELECT count(*) FROM group_members").await, 2);
    for sql in [
        "SELECT count(*) FROM challenges",
        "SELECT count(*) FROM group_events",
        "SELECT count(*) FROM notifications",
    ] {
        assert_eq!(count(&g.db, sql).await, 1, "{sql}");
    }
}

/// A deleted group does not come back with a backup.
#[sqlx::test(migrations = "./migrations")]
async fn a_deleted_group_stays_deleted_after_a_restore(db: PgPool) {
    let g = Three::new(db).await;
    run(&g.db, "CREATE TABLE a AS SELECT * FROM groups; CREATE TABLE b AS SELECT * FROM group_members").await;
    assert_eq!(g.ask(g.owner, "DELETE", format!("/groups/{}", g.group), None).await.0, 204);
    let path = std::env::temp_dir().join(format!("deletions-{}", Uuid::new_v4()));
    Worker::new(g.db.clone(), None, None, Some(path.clone())).tick().await;
    assert_eq!(count(&g.db, "SELECT count(*) FROM jobs").await, 0);
    assert!(std::fs::read_to_string(&path).unwrap().contains(&format!("GROUP {}", g.group)));
    run(&g.db, "INSERT INTO groups SELECT * FROM a; INSERT INTO group_members SELECT * FROM b").await;
    for _ in 0..2 {
        assert_eq!(reapply_deletions(&g.db, &path).await.unwrap(), (1, 0));
        assert_eq!(count(&g.db, "SELECT count(*) FROM groups").await, 0);
    }
    std::fs::remove_file(path).unwrap();
}

#[sqlx::test(migrations = "./migrations")]
async fn deleting_ones_content_or_saving_a_copy_covers_groups(db: PgPool) {
    let g = Three::new(db).await;
    let (own, foreign, event) = (Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4());
    g.new_goal(g.binh, goal(own, "WORKOUTS", 4, 0, 6)).await;
    g.new_goal(g.owner, goal(foreign, "RUN_DISTANCE", 5000, 0, 6)).await;
    g.new_event(g.binh, event, "Park", 24).await;
    g.ask(g.binh, "PUT", format!("/challenges/{foreign}/number"), Some(json!({ "value": 4200 }))).await;
    g.ask(g.binh, "PUT", format!("/events/{event}/answer"), Some(json!({ "answer": "GOING" }))).await;
    g.ask(g.owner, "PUT", format!("/events/{event}/answer"), Some(json!({ "answer": "GOING" }))).await;
    let saved = async |who| {
        let page = g.ask(who, "GET", "/me/export?part=GROUPS".into(), None).await.1;
        let mut rows: Vec<String> = page["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| format!("{} {}", i["value"].as_str().unwrap(), i["text"].as_str().unwrap_or("-")))
            .collect();
        rows.sort();
        rows
    };
    let all =
        ["ANSWER GOING -", "CHALLENGE Goal", "EVENT Run\nPark", "MEMBER -", "NUMBER RUN_DISTANCE 4200 -"];
    assert_eq!(saved(g.binh).await, all);
    assert_eq!(saved(g.owner).await, ["ANSWER GOING -", "CHALLENGE Goal", "OWNER Runners"]);
    assert_eq!(g.ask(g.binh, "DELETE", "/me/content".into(), None).await.0, 204);
    assert_eq!(saved(g.binh).await, ["MEMBER -"], "still in the group");
    assert_eq!(saved(g.owner).await, ["CHALLENGE Goal", "OWNER Runners"]);
}
