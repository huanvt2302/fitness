#![allow(clippy::unwrap_used, clippy::expect_used)]
mod common;

use common::{HOME, at, later, refusal, req, storage};
use fitness_contracts::{OccurrenceStatus, Schedule};
use fitness_mobile_core::{
    Now, Storage,
    plans::{occurrence_change, plan_get, schedule_end, schedule_save},
    reminders::{Alarms, ReminderAnswer, answer, rebuild, reminder_update, settings, show},
};
use serde_json::{Value, json};
use tempfile::TempDir;

async fn daily(store: &Storage, now: &Now, changes: Value) -> Schedule {
    let mut plan = json!({ "id": null, "title": "Gym", "activityType": "GYM", "routineId": null,
        "isRestDay": false, "startDate": "2027-01-04", "endDate": null, "localTime": "18:00",
        "weekdays": [1, 2, 3, 4, 5, 6, 7], "plannedMinutes": null, "reminderMinutesBefore": 0 });
    plan.as_object_mut().unwrap().extend(changes.as_object().unwrap().clone());
    schedule_save(store, now, req(plan)).await.unwrap()
}

async fn alarms(store: &Storage, now: &Now) -> Alarms {
    rebuild(store, now).await.unwrap()
}

async fn status(store: &Storage, now: &Now, day: &str) -> OccurrenceStatus {
    let request = req(json!({ "fromDate": day, "toDate": day }));
    plan_get(store, now, request).await.unwrap().days[0].workouts[0].status
}

#[tokio::test]
async fn editing_replaces_every_alarm() {
    let dir = TempDir::new().unwrap();
    let store = storage(&dir).await;
    let now = at("2027-01-04T07:00", HOME);
    let plan = daily(&store, &now, json!({})).await;
    let before = alarms(&store, &now).await;
    assert_eq!((before.alarms.len(), before.refresh_daily), (14, true));
    assert_eq!(alarms(&store, &now).await, before);

    daily(&store, &now, json!({ "id": plan.id, "localTime": "19:00" })).await;
    let after = alarms(&store, &now).await;
    assert_eq!(after.alarms.len(), 14);
    for (a, b) in after.alarms.iter().zip(&before.alarms) {
        assert_eq!((a.alarm_id, a.fire_at_ms), (b.alarm_id, b.fire_at_ms + 3_600_000));
    }
    schedule_end(&store, &now, req(json!({ "id": plan.id }))).await.unwrap();
    assert_eq!(alarms(&store, &now).await, Alarms::default());
}

#[tokio::test]
async fn a_new_time_zone_keeps_the_local_time() {
    let dir = TempDir::new().unwrap();
    let store = storage(&dir).await;
    let now = at("2027-01-04T07:00", HOME);
    daily(&store, &now, json!({})).await;
    let home = alarms(&store, &now).await;
    let away = alarms(&store, &Now { zone: at("2027-01-04T07:00", "America/New_York").zone, ..now }).await;
    assert_eq!(home.alarms[0].fire_at_ms, at("2027-01-04T18:00", HOME).wall_ms);
    assert_eq!(away.alarms[0].fire_at_ms, at("2027-01-04T18:00", "America/New_York").wall_ms);
}

#[tokio::test]
async fn a_reminder_that_may_still_be_waiting_stays_in_the_list_until_it_is_shown() {
    let dir = TempDir::new().unwrap();
    let store = storage(&dir).await;
    daily(&store, &at("2027-01-04T07:00", HOME), json!({})).await;
    let planned = alarms(&store, &at("2027-01-04T17:59", HOME)).await.alarms;
    assert_eq!(alarms(&store, &at("2027-01-04T18:10", HOME)).await.alarms[0], planned[0]);

    let now = at("2027-01-04T18:11", HOME);
    alarms(&store, &now).await;
    let shown = show(&store, &now, planned[0].alarm_id).await.unwrap().unwrap();
    assert_eq!((shown.title.as_str(), shown.local_time.as_str()), ("Gym", "18:00"));
    assert_eq!(alarms(&store, &now).await.alarms[0], planned[1]);
    // One that was never shown is given up after an hour.
    let next_day = at("2027-01-05T19:01", HOME);
    assert!(alarms(&store, &next_day).await.alarms[0].fire_at_ms > next_day.wall_ms);
    assert_eq!(show(&store, &now, 999).await.unwrap(), None);
}

#[tokio::test]
async fn the_buttons_of_a_reminder() {
    let dir = TempDir::new().unwrap();
    let store = storage(&dir).await;
    let now = at("2027-01-04T18:00", HOME);
    daily(&store, &now, json!({})).await;
    let first = alarms(&store, &now).await.alarms[0].clone();
    show(&store, &now, first.alarm_id).await.unwrap().unwrap();

    let snoozed = answer(&store, &now, first.alarm_id, ReminderAnswer::Snooze).await.unwrap();
    assert_eq!(snoozed.alarms[0].fire_at_ms, now.wall_ms + 15 * 60_000);
    // A new calculation does not lose it.
    assert_eq!(alarms(&store, &now).await, snoozed);
    let now = later(&now, 15);
    assert!(show(&store, &now, first.alarm_id).await.unwrap().is_some());

    answer(&store, &now, first.alarm_id, ReminderAnswer::Done).await.unwrap();
    assert_eq!(status(&store, &now, "2027-01-04").await, OccurrenceStatus::Done);
    assert_eq!(show(&store, &now, first.alarm_id).await.unwrap(), None);
    // Pressing another button of an old notification does not undo it.
    let row = answer(&store, &now, first.alarm_id, ReminderAnswer::Skip).await;
    assert!(row.is_ok() || refusal(row) == "not found");
    assert_eq!(status(&store, &now, "2027-01-04").await, OccurrenceStatus::Done);

    let second = alarms(&store, &now).await.alarms[0].clone();
    let after = answer(&store, &now, second.alarm_id, ReminderAnswer::Skip).await.unwrap();
    assert!(!after.alarms.iter().any(|a| a.alarm_id == second.alarm_id));
    assert_eq!(status(&store, &now, "2027-01-05").await, OccurrenceStatus::Skipped);
}

#[tokio::test]
async fn a_moved_workout_reminds_on_its_new_day_only() {
    let dir = TempDir::new().unwrap();
    let store = storage(&dir).await;
    let now = at("2027-01-04T07:00", HOME);
    let plan = daily(&store, &now, json!({ "weekdays": [1] })).await;
    assert_eq!(alarms(&store, &now).await.alarms.len(), 2);
    let request = json!({ "occurrence": { "scheduleId": plan.id, "originalDate": "2027-01-04" },
        "action": "MOVE", "newDate": "2027-01-06", "newTime": "06:30" });
    occurrence_change(&store, &now, req(request)).await.unwrap();
    let times: Vec<i64> = alarms(&store, &now).await.alarms.iter().map(|a| a.fire_at_ms).collect();
    let expected = ["2027-01-06T06:30", "2027-01-11T18:00"].map(|time| at(time, HOME).wall_ms);
    assert_eq!(times, expected);
}

#[tokio::test]
async fn quiet_hours_and_switching_off() {
    let dir = TempDir::new().unwrap();
    let store = storage(&dir).await;
    let now = at("2027-01-04T05:00", HOME);
    daily(&store, &now, json!({ "localTime": "06:00" })).await;
    let set = |enabled, from: Option<&str>, until: Option<&str>| {
        req(json!({ "enabled": enabled, "quietFrom": from, "quietUntil": until }))
    };
    reminder_update(&store, &now, set(true, Some("22:00"), Some("07:00"))).await.unwrap();
    let list = alarms(&store, &now).await;
    assert_eq!(list.alarms[0].fire_at_ms, at("2027-01-04T07:00", HOME).wall_ms);
    let (saved, next) = settings(&store, &now).await.unwrap();
    assert_eq!((saved.quiet_from.as_deref(), next), (Some("22:00"), Some(list.alarms[0].fire_at_ms)));

    reminder_update(&store, &now, set(false, None, None)).await.unwrap();
    assert_eq!(alarms(&store, &now).await, Alarms::default());
    assert_eq!(show(&store, &now, list.alarms[0].alarm_id).await.unwrap(), None);

    for (from, until) in [(Some("22:00"), None), (Some("22:00"), Some("22:00")), (Some("9"), Some("10:00"))] {
        assert_eq!(
            refusal(reminder_update(&store, &now, set(true, from, until)).await),
            "quietHours/invalid"
        );
    }
}

#[tokio::test]
async fn there_are_never_too_many_alarms() {
    let dir = TempDir::new().unwrap();
    let store = storage(&dir).await;
    let now = at("2027-01-04T07:00", HOME);
    for _ in 0..50 {
        daily(&store, &now, json!({})).await;
    }
    assert_eq!(alarms(&store, &now).await.alarms.len(), 100);
}

#[tokio::test]
async fn a_plan_far_ahead_asks_again_every_day() {
    let dir = TempDir::new().unwrap();
    let store = storage(&dir).await;
    let now = at("2027-01-04T07:00", HOME);
    daily(&store, &now, json!({ "startDate": "2027-06-01", "weekdays": [] })).await;
    assert_eq!(alarms(&store, &now).await, Alarms { alarms: vec![], refresh_daily: true });
    let past = alarms(&store, &at("2027-06-02T07:00", HOME)).await;
    assert!(!past.refresh_daily);
}
