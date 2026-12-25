#![allow(clippy::unwrap_used, clippy::expect_used)]
mod common;

use common::{HOME, at, refusal, req, storage};
use fitness_contracts::{ActivityRecordKind, Analytics};
use fitness_domain::{ActivityType, DataSource, NewActivity};
use fitness_mobile_core::{Now, Storage, goals, progress::analytics_get};
use serde_json::json;
use tempfile::TempDir;
use uuid::Uuid;

/// Friday 15 January 2027.
fn today() -> Now {
    at("2027-01-15T15:00", HOME)
}

async fn add(store: &Storage, day: &str, kind: ActivityType, minutes: i64, distance_m: Option<f64>) -> Uuid {
    let start = at(&format!("{day}T10:00"), HOME).wall_ms;
    let new = NewActivity {
        activity_type: kind,
        source: DataSource::Manual,
        title: None,
        started_at_ms: start,
        ended_at_ms: start + minutes * 60_000,
        utc_offset_minutes: 420,
        active_ms: minutes * 60_000,
        distance_m,
        avg_heart_rate_bpm: None,
        notes: None,
    };
    store.create_activity(new, start).await.unwrap().id
}

async fn analytics(store: &Storage, period: &str) -> Analytics {
    analytics_get(store, &today(), req(json!({ "period": period }))).await.unwrap()
}

#[tokio::test]
async fn totals_rows_of_weeks_and_records() {
    let dir = TempDir::new().unwrap();
    let store = storage(&dir).await;
    let empty = analytics(&store, "WEEK").await;
    assert_eq!((empty.periods.len(), empty.weeks_in_a_row, empty.records.len()), (12, 0, 0));
    assert_eq!(empty.periods[11].distance_m, None);

    use ActivityType::{Gym, Running, Walking};
    let long = add(&store, "2027-01-04", Running, 60, Some(10_000.0)).await;
    let fast = add(&store, "2027-01-11", Running, 20, Some(5_000.0)).await;
    add(&store, "2027-01-12", Running, 30, None).await;
    let longest = add(&store, "2027-01-13", Gym, 90, None).await;
    // Too fast for a person, and hidden by another record: neither is a record.
    add(&store, "2027-01-14", Running, 1, Some(4_000.0)).await;
    let copy = add(&store, "2027-01-14", Walking, 500, Some(50_000.0)).await;
    sqlx::query("UPDATE activity_sessions SET superseded_by = ?1 WHERE id = ?2")
        .bind(long.to_string())
        .bind(copy.to_string())
        .execute(store.writer())
        .await
        .unwrap();

    let week = analytics(&store, "WEEK").await;
    let last = &week.periods[11];
    assert_eq!((last.from_date.as_str(), last.to_date.as_str()), ("2027-01-11", "2027-01-17"));
    assert_eq!((last.workouts, last.without_distance, last.distance_m), (4, 1, Some(9_000.0)));
    assert_eq!((week.weeks_in_a_row, week.best_weeks_in_a_row), (2, 2));
    let kinds: Vec<_> = week.types.iter().map(|t| (t.activity_type, t.workouts)).collect();
    assert_eq!(kinds, [(Gym.into(), 1), (Running.into(), 3)]);
    let records: Vec<_> = week.records.iter().map(|r| (r.kind, r.session_id)).collect();
    use ActivityRecordKind::{FastestRun, LongestRun, LongestWorkout};
    assert_eq!(records, [(LongestRun, long), (FastestRun, fast), (LongestWorkout, longest)]);
    assert!((week.records[1].value - 240.0).abs() < 0.001);

    let month = analytics(&store, "MONTH").await;
    assert_eq!((month.periods[11].from_date.as_str(), month.periods[11].workouts), ("2027-01-01", 5));
}

#[tokio::test]
async fn a_changed_goal_does_not_change_past_weeks() {
    let dir = TempDir::new().unwrap();
    let store = storage(&dir).await;
    add(&store, "2027-01-04", ActivityType::Running, 60, Some(10_000.0)).await;
    add(&store, "2027-01-11", ActivityType::Running, 60, None).await;
    let save = |target: u32, paused: bool| {
        req(json!({ "kind": "WEEKLY_RUN_DISTANCE", "target": target, "paused": paused }))
    };
    goals::goal_save(&store, &at("2027-01-06T08:00", HOME), save(8_000, false)).await.unwrap();
    let now = today();
    let goal = goals::goal_save(&store, &now, save(20_000, false)).await.unwrap().goals.remove(0);
    let weeks: Vec<_> =
        goal.weeks[5..].iter().map(|w| (w.value, w.target, w.reached, w.without_distance)).collect();
    assert_eq!(weeks, [(0, None, false, 0), (10_000, Some(8_000), true, 0), (0, Some(20_000), false, 1)]);
    // Again in the same week: replaced.
    let goal = goals::goal_save(&store, &now, save(5_000, true)).await.unwrap().goals.remove(0);
    assert_eq!((goal.target, goal.paused, goal.weeks[6].target), (5_000, true, Some(8_000)));
    assert_eq!(refusal(goals::goal_save(&store, &now, save(10, false)).await), "target/outOfRange");
    let end = json!({ "kind": "WEEKLY_RUN_DISTANCE" });
    assert!(goals::goal_end(&store, &now, req(end.clone())).await.unwrap().goals.is_empty());
    assert_eq!(refusal(goals::goal_end(&store, &now, req(end)).await), "not found");
}

#[tokio::test]
async fn habits_are_ticked_for_one_week_back() {
    let dir = TempDir::new().unwrap();
    let store = storage(&dir).await;
    let now = today();
    let new = json!({ "id": null, "name": "Stretch", "daysPerWeek": 3 });
    let habit = goals::habit_save(&store, &now, req(new.clone())).await.unwrap().habits.remove(0);
    let check = |date: &str, done: bool| req(json!({ "id": habit.id, "date": date, "done": done }));
    for (day, done) in [
        ("2027-01-15", true),
        ("2027-01-15", true),
        ("2027-01-14", true),
        ("2027-01-14", false),
        ("2027-01-09", true),
    ] {
        goals::habit_check(&store, &now, check(day, done)).await.unwrap();
    }
    let shown = goals::goal_list(&store, &now).await.unwrap().habits.remove(0);
    assert_eq!(shown.checked_dates, ["2027-01-09", "2027-01-15"]);
    assert_eq!(shown.weeks[6..].iter().map(|w| w.days).collect::<Vec<_>>(), [1, 1]);
    for day in ["2027-01-16", "2027-01-08"] {
        assert_eq!(refusal(goals::habit_check(&store, &now, check(day, true)).await), "date/outOfRange");
    }
    for _ in 1..20 {
        goals::habit_save(&store, &now, req(new.clone())).await.unwrap();
    }
    assert_eq!(refusal(goals::habit_save(&store, &now, req(new)).await), "habits/limit");
    let left = goals::habit_archive(&store, &now, req(json!({ "id": habit.id }))).await.unwrap();
    assert_eq!(left.habits.len(), 19);
}
