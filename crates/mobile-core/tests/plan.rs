#![allow(clippy::unwrap_used, clippy::expect_used)]
mod common;

use common::{HOME, at, refusal, req, storage};
use fitness_contracts::{OccurrenceStatus, PlannedWorkout, Schedule};
use fitness_mobile_core::{
    CoreError, Now, Storage,
    activities::activity_create,
    plans::{occurrence_change, plan_get, schedule_end, schedule_get, schedule_save},
    workouts::{session_discard, timer_start},
};
use serde_json::{Value, json};
use tempfile::TempDir;

/// Monday, Wednesday and Friday at 18:00, from Monday 4 January 2027.
fn gym() -> Value {
    json!({ "id": null, "title": "Gym", "activityType": "GYM", "routineId": null, "isRestDay": false,
        "startDate": "2027-01-04", "endDate": null, "localTime": "18:00", "weekdays": [1, 3, 5],
        "plannedMinutes": 60, "reminderMinutesBefore": 30 })
}

fn with(mut plan: Value, changes: Value) -> Value {
    plan.as_object_mut().unwrap().extend(changes.as_object().unwrap().clone());
    plan
}

async fn save(store: &Storage, now: &Now, plan: Value) -> Result<Schedule, CoreError> {
    schedule_save(store, now, req(plan)).await
}

async fn change(
    store: &Storage,
    now: &Now,
    plan: &Schedule,
    day: &str,
    what: Value,
) -> Result<(), CoreError> {
    let request = json!({ "occurrence": { "scheduleId": plan.id, "originalDate": day },
        "action": "DONE", "newDate": null, "newTime": null });
    occurrence_change(store, now, req(with(request, what))).await
}

async fn workouts(store: &Storage, now: &Now, from: &str, to: &str) -> Vec<PlannedWorkout> {
    let plan = plan_get(store, now, req(json!({ "fromDate": from, "toDate": to }))).await.unwrap();
    plan.days.into_iter().flat_map(|day| day.workouts).collect()
}

/// Every workout as `MM-DD HH:MM STATUS`.
async fn list(store: &Storage, now: &Now, from: &str, to: &str) -> Vec<String> {
    let found = workouts(store, now, from, to).await;
    found.iter().map(|w| format!("{} {} {:?}", &w.date[5..], w.local_time, w.status)).collect()
}

#[tokio::test]
async fn a_plan_repeats_on_its_days_and_a_change_keeps_the_past() {
    let dir = TempDir::new().unwrap();
    let store = storage(&dir).await;
    let first = at("2027-01-04T07:00", HOME);
    let plan = save(&store, &first, gym()).await.unwrap();
    assert_eq!(plan.weekdays, [1, 3, 5]);
    change(&store, &first, &plan, "2027-01-04", json!({})).await.unwrap();

    // On Thursday, the time changes to 19:00.
    let thursday = at("2027-01-07T07:00", HOME);
    let edit = with(gym(), json!({ "id": plan.id, "localTime": "19:00", "startDate": "2027-01-07" }));
    let new = save(&store, &thursday, edit).await.unwrap();
    assert_ne!(new.id, plan.id);
    assert_eq!(
        list(&store, &thursday, "2027-01-04", "2027-01-11").await,
        ["01-04 18:00 Done", "01-06 18:00 Past", "01-08 19:00 Planned", "01-11 19:00 Planned"]
    );
    // The old one has ended and cannot be changed again.
    let again = with(gym(), json!({ "id": plan.id, "startDate": "2027-01-08" }));
    let friday = at("2027-01-08T07:00", HOME);
    assert_eq!(refusal(save(&store, &friday, again).await), "schedule/past");
}

#[tokio::test]
async fn small_changes_do_not_make_a_second_plan() {
    let dir = TempDir::new().unwrap();
    let store = storage(&dir).await;
    let plan = save(&store, &at("2027-01-04T07:00", HOME), gym()).await.unwrap();
    let thursday = at("2027-01-07T07:00", HOME);
    let shown = schedule_get(&store, &thursday, req(json!({ "id": plan.id }))).await.unwrap();
    assert_eq!(shown.start_date, "2027-01-07");
    let changes = json!({ "id": plan.id, "startDate": "2027-01-07", "plannedMinutes": 45,
        "endDate": "2027-01-10" });
    let same = save(&store, &thursday, with(gym(), changes)).await.unwrap();
    assert_eq!(same.id, plan.id);
    assert_eq!(list(&store, &thursday, "2027-01-04", "2027-01-20").await.len(), 3);
}

#[tokio::test]
async fn what_was_moved_or_done_goes_along_with_a_changed_plan() {
    let dir = TempDir::new().unwrap();
    let store = storage(&dir).await;
    let plan = save(&store, &at("2027-01-04T07:00", HOME), gym()).await.unwrap();
    let friday = at("2027-01-08T20:00", HOME);
    change(&store, &friday, &plan, "2027-01-08", json!({})).await.unwrap();
    let to_tuesday = json!({ "action": "MOVE", "newDate": "2027-01-12", "newTime": "06:30" });
    change(&store, &friday, &plan, "2027-01-11", to_tuesday).await.unwrap();
    let edit = with(gym(), json!({ "id": plan.id, "startDate": "2027-01-08", "localTime": "19:00" }));
    save(&store, &friday, edit).await.unwrap();
    assert_eq!(
        list(&store, &friday, "2027-01-08", "2027-01-13").await,
        ["01-08 19:00 Done", "01-12 06:30 Planned", "01-13 19:00 Planned"]
    );
}

#[tokio::test]
async fn a_done_day_stays_when_its_weekday_leaves_the_plan() {
    let dir = TempDir::new().unwrap();
    let store = storage(&dir).await;
    let monday = at("2027-01-04T20:00", HOME);
    let plan = save(&store, &monday, gym()).await.unwrap();
    change(&store, &monday, &plan, "2027-01-04", json!({})).await.unwrap();
    save(&store, &monday, with(gym(), json!({ "id": plan.id, "weekdays": [2] }))).await.unwrap();
    assert_eq!(
        list(&store, &monday, "2027-01-04", "2027-01-08").await,
        ["01-04 18:00 Done", "01-05 18:00 Planned"]
    );
    // A plan with a record cannot turn into a rest day.
    let rest = with(gym(), json!({ "id": plan.id, "weekdays": [1, 2], "isRestDay": true }));
    save(&store, &monday, rest).await.unwrap();
    assert_eq!(list(&store, &monday, "2027-01-04", "2027-01-08").await, ["01-04 18:00 Done"]);
}

#[tokio::test]
async fn rest_days_skipping_moving_and_restoring() {
    let dir = TempDir::new().unwrap();
    let store = storage(&dir).await;
    let now = at("2027-01-04T07:00", HOME);
    let plan = save(&store, &now, gym()).await.unwrap();
    let rest = with(gym(), json!({ "title": "", "weekdays": [3], "isRestDay": true }));
    let rest = save(&store, &now, rest).await.unwrap();
    assert_eq!((rest.title.as_str(), rest.reminder_minutes_before), ("", None));
    change(&store, &now, &plan, "2027-01-08", json!({ "action": "SKIP" })).await.unwrap();
    assert_eq!(
        list(&store, &now, "2027-01-04", "2027-01-08").await,
        ["01-04 18:00 Planned", "01-06 18:00 Rest", "01-08 18:00 Skipped"]
    );
    // Someone who moves a workout to a rest day wants it there.
    let move_it = json!({ "action": "MOVE", "newDate": "2027-01-06", "newTime": null });
    change(&store, &now, &plan, "2027-01-04", move_it).await.unwrap();
    let found = workouts(&store, &now, "2027-01-04", "2027-01-06").await;
    assert_eq!(found.iter().filter(|w| w.status == OccurrenceStatus::Planned).count(), 1);
    for day in ["2027-01-04", "2027-01-08"] {
        change(&store, &now, &plan, day, json!({ "action": "RESTORE" })).await.unwrap();
    }
    // One rest day can be skipped, and the workout is planned again.
    change(&store, &now, &rest, "2027-01-06", json!({ "action": "SKIP" })).await.unwrap();
    assert_eq!(
        list(&store, &now, "2027-01-04", "2027-01-08").await,
        ["01-04 18:00 Planned", "01-06 18:00 Planned", "01-08 18:00 Planned"]
    );
}

#[tokio::test]
async fn refused_changes_of_one_workout() {
    let dir = TempDir::new().unwrap();
    let store = storage(&dir).await;
    let now = at("2027-01-04T20:00", HOME);
    let plan = save(&store, &now, gym()).await.unwrap();
    let cases = [
        ("2027-01-05", json!({ "action": "SKIP" }), "not found"),
        ("2027-01-06", json!({ "action": "DONE" }), "occurrence/invalid"),
        ("2027-01-06", json!({ "action": "MOVE" }), "newDate/invalid"),
        ("2027-01-06", json!({ "action": "MOVE", "newDate": "2027-01-03" }), "newDate/outOfRange"),
        ("2027-01-06", json!({ "action": "MOVE", "newDate": "2028-02-01" }), "newDate/outOfRange"),
        (
            "2027-01-06",
            json!({ "action": "MOVE", "newDate": "2027-01-07", "newTime": "7:00" }),
            "newTime/invalid",
        ),
    ];
    for (day, what, expected) in cases {
        assert_eq!(refusal(change(&store, &now, &plan, day, what).await), expected);
    }
    change(&store, &now, &plan, "2027-01-04", json!({})).await.unwrap();
    let skip = change(&store, &now, &plan, "2027-01-04", json!({ "action": "SKIP" })).await;
    assert_eq!(refusal(skip), "occurrence/done");
    change(&store, &now, &plan, "2027-01-04", json!({ "action": "RESTORE" })).await.unwrap();
    assert_eq!(list(&store, &now, "2027-01-04", "2027-01-04").await, ["01-04 18:00 Planned"]);
}

#[tokio::test]
async fn a_record_fulfils_one_planned_workout() {
    let dir = TempDir::new().unwrap();
    let store = storage(&dir).await;
    let now = at("2027-01-04T20:00", HOME);
    let plan = save(&store, &now, gym()).await.unwrap();
    change(&store, &now, &plan, "2027-01-04", json!({ "action": "SKIP" })).await.unwrap();
    let place = json!({ "scheduleId": plan.id, "originalDate": "2027-01-04" });
    let start = json!({ "activityType": "GYM", "title": null, "occurrence": place, "utcOffsetMinutes": 420 });
    let open = timer_start(&store, &now, req(start.clone())).await.unwrap();
    assert_eq!(open.title.as_deref(), Some("Gym"));
    assert_eq!(list(&store, &now, "2027-01-04", "2027-01-04").await, ["01-04 18:00 InProgress"]);
    session_discard(&store, &now, req(json!({ "sessionId": open.session_id }))).await.unwrap();
    assert_eq!(list(&store, &now, "2027-01-04", "2027-01-04").await, ["01-04 18:00 Planned"]);

    let entry = json!({ "activityType": "GYM", "title": null, "startedAtMs": now.wall_ms - 3_600_000,
        "endedAtMs": now.wall_ms, "utcOffsetMinutes": 420, "activeMs": 3_600_000, "distanceM": null,
        "notes": null, "occurrence": place });
    let saved = activity_create(&store, &now, req(entry.clone())).await.unwrap();
    let found = workouts(&store, &now, "2027-01-04", "2027-01-04").await;
    assert_eq!((found[0].status, found[0].session_id), (OccurrenceStatus::Done, Some(saved.id)));
    assert_eq!(refusal(activity_create(&store, &now, req(entry)).await), "occurrence/done");
    assert_eq!(refusal(timer_start(&store, &now, req(start)).await), "occurrence/done");
    let restore = change(&store, &now, &plan, "2027-01-04", json!({ "action": "RESTORE" })).await;
    assert_eq!(refusal(restore), "occurrence/done");
}

#[tokio::test]
async fn ending_a_plan_keeps_what_was_done() {
    let dir = TempDir::new().unwrap();
    let store = storage(&dir).await;
    let monday = at("2027-01-04T20:00", HOME);
    let unused = save(&store, &monday, gym()).await.unwrap();
    schedule_end(&store, &monday, req(json!({ "id": unused.id }))).await.unwrap();
    assert!(list(&store, &monday, "2027-01-04", "2027-01-20").await.is_empty());

    let plan = save(&store, &monday, gym()).await.unwrap();
    change(&store, &monday, &plan, "2027-01-04", json!({})).await.unwrap();
    // The one of Wednesday waits on Saturday.
    let to_saturday = json!({ "action": "MOVE", "newDate": "2027-01-09" });
    change(&store, &monday, &plan, "2027-01-06", to_saturday).await.unwrap();
    let friday = at("2027-01-08T20:00", HOME);
    schedule_end(&store, &friday, req(json!({ "id": plan.id }))).await.unwrap();
    let left = list(&store, &friday, "2027-01-04", "2027-01-20").await;
    assert!(left.contains(&"01-04 18:00 Done".to_owned()));
    assert!(!left.iter().any(|w| w.contains("Planned")), "{left:?}");
}

#[tokio::test]
async fn wrong_plans_are_refused() {
    let dir = TempDir::new().unwrap();
    let store = storage(&dir).await;
    let now = at("2027-01-04T07:00", HOME);
    for (changes, expected) in [
        (json!({ "title": "  " }), "title/required"),
        (json!({ "weekdays": [0] }), "weekdays/invalid"),
        (json!({ "startDate": "2027-01-03" }), "startDate/outOfRange"),
        (json!({ "startDate": "2027-1-4" }), "startDate/invalid"),
        (json!({ "startDate": "2027-02-30" }), "startDate/invalid"),
        (json!({ "endDate": "2027-01-03" }), "endDate/outOfRange"),
        (json!({ "localTime": "24:00" }), "localTime/invalid"),
        (json!({ "plannedMinutes": 0 }), "plannedMinutes/outOfRange"),
        (json!({ "reminderMinutesBefore": 1441 }), "reminderMinutesBefore/outOfRange"),
        (json!({ "routineId": uuid::Uuid::from_u128(5) }), "not found"),
        (json!({ "id": uuid::Uuid::from_u128(5) }), "not found"),
    ] {
        assert_eq!(refusal(save(&store, &now, with(gym(), changes)).await), expected);
    }
    for _ in 0..50 {
        save(&store, &now, gym()).await.unwrap();
    }
    assert_eq!(refusal(save(&store, &now, gym()).await), "schedule/limit");
    let days = |to: &str| req(json!({ "fromDate": "2027-01-04", "toDate": to }));
    assert!(plan_get(&store, &now, days("2027-02-14")).await.is_ok());
    for to in ["2027-02-15", "2027-01-03", "9999-12-31"] {
        assert_eq!(refusal(plan_get(&store, &now, days(to)).await), "toDate/outOfRange");
    }
}
