#![allow(clippy::unwrap_used, clippy::expect_used)]
mod common;

use common::{HOME, Phone, at, fake::Fault, fake::post, refusal, req, storage, user};
use fitness_contracts::{Journey, MilestoneKind, Species};
use fitness_domain::{ActivityType, DataSource, NewActivity};
use fitness_mobile_core::{
    Storage, goals,
    journey::journey_get,
    plans,
    widget::{self, WidgetCompanion, WidgetWorkout},
};
use serde_json::{Value, json};
use tempfile::TempDir;

async fn add(store: &Storage, day: &str, kind: ActivityType, distance_m: Option<f64>) {
    let start = at(&format!("{day}T10:00"), HOME).wall_ms;
    let new = NewActivity {
        activity_type: kind,
        source: DataSource::Manual,
        title: None,
        started_at_ms: start,
        ended_at_ms: start + 1_800_000,
        utc_offset_minutes: 420,
        active_ms: 1_800_000,
        distance_m,
        avg_heart_rate_bpm: None,
        notes: None,
    };
    store.create_activity(new, start).await.unwrap();
}

async fn journey(store: &Storage, before: Option<&str>) -> Journey {
    journey_get(store, req(json!({ "before": before }))).await.unwrap()
}

#[tokio::test]
async fn months_with_something_in_them_come_newest_first() {
    let dir = TempDir::new().unwrap();
    let store = storage(&dir).await;
    assert_eq!(
        journey(&store, None).await,
        Journey { months: vec![], next_before: None, photos_read_at_ms: None }
    );
    use ActivityType::{Gym, Running};
    for month in ["2026-01", "2026-02", "2026-04", "2026-05", "2026-06", "2026-07", "2026-08"] {
        add(&store, &format!("{month}-03"), Running, Some(6_000.0)).await;
    }
    add(&store, "2026-08-04", Running, None).await;
    add(&store, "2026-08-05", Gym, None).await;
    add(&store, "2026-08-31", Running, Some(12_000.0)).await;

    let first = journey(&store, None).await;
    let months: Vec<_> = first.months.iter().map(|m| m.month.as_str()).collect();
    assert_eq!(months, ["2026-08", "2026-07", "2026-06", "2026-05", "2026-04", "2026-02"]);
    let august = &first.months[0];
    assert_eq!((august.workouts, august.without_distance, august.distance_m), (4, 1, Some(18_000.0)));
    use MilestoneKind::{FirstWorkout, RunDistance, RunDistanceTotal, WorkoutsTotal};
    let found: Vec<_> = august.milestones.iter().map(|m| (m.kind, m.value, m.date.as_str())).collect();
    // Newest first, and one run that passes several distances has one line for them.
    assert_eq!(
        found,
        [
            (RunDistanceTotal, 50_000, "2026-08-31"),
            (RunDistance, 10_000, "2026-08-31"),
            (WorkoutsTotal, 10, "2026-08-31"),
        ]
    );
    assert_eq!(first.next_before.as_deref(), Some("2026-02"));
    let rest = journey(&store, Some("2026-02")).await;
    assert_eq!((rest.months.len(), rest.next_before), (1, None));
    let kinds: Vec<_> = rest.months[0].milestones.iter().map(|m| (m.kind, m.value)).collect();
    assert_eq!(kinds, [(RunDistance, 5_000), (FirstWorkout, 1)]);
    for bad in ["2026-2", "2026-13", "x", "2026-02-01", ""] {
        assert_eq!(refusal(journey_get(&store, req(json!({ "before": bad }))).await), "before/invalid");
    }
}

fn own_post(number: u128, day: &str) -> Value {
    let mut post = post(&user(number).to_string(), user(1), &user(number + 1).to_string(), "words");
    post["publishedAtMs"] = json!(at(&format!("{day}T23:30"), HOME).wall_ms);
    post
}

#[tokio::test]
async fn photos_are_replaced_only_by_a_whole_list() {
    let (phone, core) = Phone::signed_in().await;
    let now = at("2026-12-26T09:00", HOME);
    let account = core.account().unwrap();
    phone.server.with(|s| {
        s.posts.extend([own_post(20, "2026-11-30"), own_post(10, "2026-12-01")]);
        s.posts.push(post(&user(30).to_string(), user(2), &user(31).to_string(), "a friend's"));
    });
    core.journey_read_photos(&now).await.unwrap();
    let seen = journey(&account.storage, None).await;
    let photos: Vec<_> = seen.months.iter().map(|m| (m.month.as_str(), m.photos[0].post_id)).collect();
    assert_eq!(photos, [("2026-12", user(10)), ("2026-11", user(20))], "by the day of this phone");
    assert_eq!((seen.months[0].photos[0].width, seen.photos_read_at_ms), (40, Some(now.wall_ms)));

    // Many pages, of which the second fails: everything stays.
    let mine = format!("GET /users/{}/posts", user(1));
    phone.server.reply(&mine, 200, json!({ "items": [own_post(40, "2026-12-02")], "nextCursor": "more" }));
    phone.server.fault(&format!("{mine}?limit=50&cursor=more"), Fault::Before(500));
    assert!(core.journey_read_photos(&now).await.is_err());
    assert_eq!(journey(&account.storage, None).await, seen);
    // Never more than 20 pages.
    let before = phone.server.seen(&mine).len();
    core.journey_read_photos(&now).await.unwrap();
    assert_eq!(phone.server.seen(&mine).len() - before, 20);
    assert_eq!(journey(&account.storage, None).await.months[0].photos.len(), 1);

    core.delete_post(req(json!({ "postId": user(40) }))).await.unwrap();
    assert!(journey(&account.storage, None).await.months.is_empty());
    phone.server.with(|s| s.replies.clear());
    core.journey_read_photos(&now).await.unwrap();
    assert!(core.delete_content().await.unwrap());
    let empty = journey(&account.storage, None).await;
    assert_eq!((empty.months.len(), empty.photos_read_at_ms), (0, None));
}

#[tokio::test]
async fn photos_are_deleted_at_sign_out() {
    let (phone, core) = Phone::signed_in().await;
    phone.server.with(|s| s.posts.push(own_post(20, "2026-11-30")));
    core.journey_read_photos(&at("2026-12-26T09:00", HOME)).await.unwrap();
    assert!(!phone.files_with(&user(21).to_string()).is_empty());
    core.sign_out().await.unwrap();
    assert!(phone.files_with(&user(21).to_string()).is_empty());
}

#[tokio::test]
async fn the_widget_shows_only_what_was_turned_on() {
    let dir = TempDir::new().unwrap();
    let store = storage(&dir).await;
    // Friday.
    let now = at("2027-01-15T15:00", HOME);
    add(&store, "2027-01-10", ActivityType::Gym, None).await;
    add(&store, "2027-01-11", ActivityType::Gym, None).await;
    add(&store, "2027-01-15", ActivityType::Running, None).await;
    // Without a choice only the companion. This week counts, and the streak lasts until the end of the next one.
    let first = widget::view(&store, &now).await.unwrap().unwrap();
    assert!(first.week.is_none() && first.plan.is_none());
    let companion = |level, streak, color, days_left| {
        Some(WidgetCompanion { species: Species::Fox, stage: 1, level, streak, color, days_left })
    };
    assert_eq!(first.companion, companion(2, 1, 1, 0));
    assert_eq!(
        widget::view(&store, &at("2027-01-18T08:00", HOME)).await.unwrap().unwrap().companion,
        companion(2, 1, 1, 2)
    );
    assert_eq!(
        widget::view(&store, &at("2027-01-25T08:00", HOME)).await.unwrap().unwrap().companion,
        companion(2, 0, 0, 2)
    );
    let turn = async |week: bool, plan: bool| {
        widget::update(&store, &req(json!({ "showCompanion": false, "showWeek": week, "showPlan": plan })))
            .await
            .unwrap();
        widget::view(&store, &now).await.unwrap()
    };
    let week = turn(true, false).await.unwrap();
    assert!(week.plan.is_none() && week.companion.is_none());
    let week = week.week.unwrap();
    assert_eq!((week.workouts, week.minutes, week.goal), (2, 60, None));
    let goal = |paused: bool| req(json!({ "kind": "WEEKLY_WORKOUTS", "target": 4, "paused": paused }));
    goals::goal_save(&store, &now, goal(false)).await.unwrap();
    assert_eq!(turn(true, false).await.unwrap().week.unwrap().goal, Some(4));
    goals::goal_save(&store, &now, goal(true)).await.unwrap();
    assert_eq!(turn(true, false).await.unwrap().week.unwrap().goal, None);

    let plan = async |title: &str, date: &str, time: &str| {
        let request = json!({ "id": null, "title": title, "activityType": "RUNNING", "routineId": null,
            "isRestDay": false, "startDate": date, "endDate": null, "localTime": time, "weekdays": [],
            "plannedMinutes": null, "reminderMinutesBefore": null });
        plans::schedule_save(&store, &now, req(request)).await.unwrap();
        turn(false, true).await.unwrap().plan.unwrap().next
    };
    assert_eq!(plan("Too far", "2027-01-23", "08:00").await, None);
    assert_eq!(plan("Earlier today", "2027-01-15", "14:59").await, None);
    let workout = |title: &str, date: &str, time: &str| {
        Some(WidgetWorkout { title: title.into(), date: date.into(), local_time: time.into() })
    };
    assert_eq!(plan("In a week", "2027-01-22", "18:00").await, workout("In a week", "2027-01-22", "18:00"));
    assert_eq!(plan("Now", "2027-01-15", "15:00").await, workout("Now", "2027-01-15", "15:00"));
    assert_eq!(turn(false, false).await, None);
}
