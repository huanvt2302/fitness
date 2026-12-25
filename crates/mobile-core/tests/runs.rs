#![allow(clippy::unwrap_used, clippy::expect_used)]
mod common;

use std::sync::Arc;

use common::{HOME, NOW, TestClock, at, refusal, req, storage};
use fitness_contracts::{EditScope, OccurrenceStatus, RouteState, RunState};
use fitness_domain::fitness::recorder::Sample;
use fitness_mobile_core::{
    Clock, CoreError, Now, Storage,
    activities::{activity_delete, activity_get, activity_update},
    plans, progress, running,
    runs::{RunCommand, RunService},
    workouts,
};
use serde_json::json;
use tempfile::TempDir;
use uuid::Uuid;

async fn service(store: &Storage, clock: &Arc<TestClock>) -> RunService {
    RunService::new(store.clone(), clock.clone()).await.unwrap()
}

/// Moves 3 m each second from `from_m`, using invented coordinates.
async fn run_for(service: &RunService, clock: &TestClock, id: Uuid, seconds: u32, from_m: f64) {
    for n in 0..seconds {
        clock.advance(1);
        let sample = Sample {
            mono_ms: clock.mono_ms(),
            wall_ms: clock.wall_ms(),
            latitude: (from_m + f64::from(n) * 3.0) / 111_195.0,
            longitude: 0.0,
            accuracy_m: Some(5.0),
            altitude_m: None,
        };
        service.append(id, &[sample]).await.unwrap();
    }
}

async fn points(store: &Storage) -> i64 {
    sqlx::query_scalar("SELECT COUNT(*) FROM route_points").fetch_one(store.reader()).await.unwrap()
}

#[tokio::test]
async fn a_finished_run_becomes_an_activity() {
    let dir = TempDir::new().unwrap();
    let (store, clock) = (storage(&dir).await, Arc::new(TestClock::new()));
    let service = service(&store, &clock).await;
    let id = service.start(420, None).await.unwrap().session_id;
    run_for(&service, &clock, id, 101, 0.0).await;
    service.command(id, RunCommand::Pause).await.unwrap();
    clock.advance(600);
    service.command(id, RunCommand::Resume).await.unwrap();
    run_for(&service, &clock, id, 100, 500.0).await;
    let done = service.command(id, RunCommand::Finish).await.unwrap();
    assert_eq!((done.state, done.active_ms), (RunState::Completed, 201_000));
    assert!(service.current().await.is_none());
    let saved = store.activity(id).await.unwrap();
    assert_eq!((saved.active_ms, saved.started_at_ms), (201_000, NOW));
    assert!((saved.distance_m.unwrap() - 597.0).abs() < 1.0);
    assert_eq!(points(&store).await, 201);
}

#[tokio::test]
async fn only_one_run_can_be_open() {
    let dir = TempDir::new().unwrap();
    let (store, clock) = (storage(&dir).await, Arc::new(TestClock::new()));
    let service = service(&store, &clock).await;
    service.start(0, None).await.unwrap();
    assert!(matches!(service.start(0, None).await, Err(CoreError::ConflictIn("activity", "open"))));
    assert!(matches!(service.append(Uuid::nil(), &[]).await, Err(CoreError::NotFound)));
}

#[tokio::test]
async fn a_lost_process_loses_no_saved_point() {
    let dir = TempDir::new().unwrap();
    let (store, clock) = (storage(&dir).await, Arc::new(TestClock::new()));
    let first = service(&store, &clock).await;
    let id = first.start(0, None).await.unwrap().session_id;
    run_for(&first, &clock, id, 50, 0.0).await;
    drop(first);
    store.close().await;
    clock.advance(300);
    clock.reboot();

    let store = storage(&dir).await;
    let second = service(&store, &clock).await;
    let found = second.current().await.unwrap();
    assert_eq!((found.session_id, found.state, found.active_ms), (id, RunState::Interrupted, 50_000));
    assert_eq!(points(&store).await, 50);

    let resumed = second.command(id, RunCommand::Resume).await.unwrap();
    assert_eq!((resumed.state, resumed.gap_ms), (RunState::Recording, 300_000));
    run_for(&second, &clock, id, 10, 5000.0).await;
    let done = second.command(id, RunCommand::Finish).await.unwrap();
    assert_eq!((done.active_ms, done.saved_points), (60_000, 60));
    // 147 m before the loss and 27 m after it. The jump between them is not counted.
    assert!((done.distance_m.unwrap() - 174.0).abs() < 1.0);
}

#[tokio::test]
async fn an_interrupted_run_can_be_saved_or_discarded() {
    for (choice, activities) in [(RunCommand::Finish, 1), (RunCommand::Discard, 0)] {
        let dir = TempDir::new().unwrap();
        let (store, clock) = (storage(&dir).await, Arc::new(TestClock::new()));
        let first = service(&store, &clock).await;
        let id = first.start(0, None).await.unwrap().session_id;
        run_for(&first, &clock, id, 20, 0.0).await;
        drop(first);
        clock.advance(4000);
        let second = service(&store, &clock).await;
        second.command(id, choice).await.unwrap();
        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM activity_sessions")
            .fetch_one(store.reader())
            .await
            .unwrap();
        assert_eq!(count, activities);
        assert_eq!(points(&store).await, activities * 20);
        if choice == RunCommand::Finish {
            assert_eq!(store.activity(id).await.unwrap().ended_at_ms, NOW + 20_000);
        }
        second.start(0, None).await.unwrap();
    }
}

#[tokio::test]
async fn subscribers_see_the_latest_state() {
    let dir = TempDir::new().unwrap();
    let (store, clock) = (storage(&dir).await, Arc::new(TestClock::new()));
    let service = service(&store, &clock).await;
    let mut progress = service.subscribe();
    let id = service.start(0, None).await.unwrap().session_id;
    run_for(&service, &clock, id, 5, 0.0).await;
    progress.changed().await.unwrap();
    assert_eq!(progress.borrow().as_ref().unwrap().saved_points, 5);
}

/// One finished run of `seconds` at 3 m/s.
async fn finished(service: &RunService, clock: &TestClock, seconds: u32) -> Uuid {
    let id = service.start(420, None).await.unwrap().session_id;
    run_for(service, clock, id, seconds, 0.0).await;
    service.command(id, RunCommand::Finish).await.unwrap();
    id
}

async fn count(store: &Storage, table: &str) -> i64 {
    let sql = sqlx::AssertSqlSafe(format!("SELECT COUNT(*) FROM {table}"));
    sqlx::query_scalar(sql).fetch_one(store.reader()).await.unwrap()
}

#[tokio::test]
async fn kilometres_and_gaps_are_saved_with_the_run() {
    let dir = TempDir::new().unwrap();
    let (store, clock) = (storage(&dir).await, Arc::new(TestClock::new()));
    let service = service(&store, &clock).await;
    let id = service.start(420, None).await.unwrap().session_id;
    run_for(&service, &clock, id, 400, 0.0).await;
    let now = service.current().await.unwrap();
    assert_eq!(now.last_split.unwrap().position, 1);
    assert_eq!((now.pace_s_per_km, now.current_pace_s_per_km), (Some(334), Some(335)));
    // 40 seconds without a signal, then 100 seconds in which the service was not alive.
    for _ in 0..4 {
        clock.advance(10);
        service.append(id, &[]).await.unwrap();
    }
    assert!(!service.needs_service().await);
    clock.advance(100);
    assert!(service.needs_service().await);
    assert!(!service.current().await.unwrap().has_signal);
    let after = service.append(id, &[]).await.unwrap();
    assert_eq!((after.state, after.gap_ms, after.no_signal_ms), (RunState::Recording, 100_000, 40_000));
    assert!(!service.needs_service().await);
    service.command(id, RunCommand::Finish).await.unwrap();

    let run = running::get(&store, id).await.unwrap();
    assert_eq!((run.gap_ms, run.no_signal_ms, run.route_deleted), (100_000, 40_000, false));
    assert_eq!(
        run.splits.iter().map(|s| (s.position, s.has_gap)).collect::<Vec<_>>(),
        [(1, false), (2, true)]
    );
    assert_eq!(run.splits.iter().map(|s| s.active_ms).sum::<i64>(), 440_000);

    // One pace everywhere: 1197 m in 400 seconds with a signal.
    let shown = activity_get(&store, &at("2027-01-16T07:00", HOME), req(json!({ "id": id }))).await.unwrap();
    assert_eq!((shown.pace_s_per_km, shown.edit), (Some(334), EditScope::Words));
    let list = running::list(&store, None).await.unwrap();
    assert_eq!((list.items.len(), list.items[0].pace_s_per_km, list.items[0].counted), (1, Some(334), true));
    let period = req(json!({ "period": "WEEK" }));
    let records =
        progress::analytics_get(&store, &at("2027-01-16T07:00", HOME), period).await.unwrap().records;
    let fastest =
        records.iter().find(|r| r.kind == fitness_contracts::ActivityRecordKind::FastestRun).unwrap();
    assert!((fastest.value - 334.2).abs() < 0.5, "{}", fastest.value);
}

#[tokio::test]
async fn deleting_a_route_keeps_the_run() {
    let dir = TempDir::new().unwrap();
    let (store, clock) = (storage(&dir).await, Arc::new(TestClock::new()));
    let service = service(&store, &clock).await;
    let id = finished(&service, &clock, 400).await;
    let first = running::route(&store, id, false).await.unwrap();
    assert_eq!(first.state, RouteState::Available);
    assert_eq!((first.shape.as_ref().unwrap().start, first.shape.unwrap().end), (None, None));
    let whole = running::route(&store, id, true).await.unwrap().shape.unwrap();
    assert!(whole.start.is_some() && whole.end.is_some());

    let before = running::get(&store, id).await.unwrap();
    let after = running::delete_route(&store, id, NOW).await.unwrap();
    assert!(after.route_deleted);
    assert_eq!(after.splits, before.splits);
    assert_eq!(running::delete_route(&store, id, NOW + 1).await.unwrap(), after);
    assert_eq!(running::route(&store, id, true).await.unwrap().state, RouteState::Deleted);
    assert_eq!(points(&store).await, 0);
    assert!(store.activity(id).await.unwrap().distance_m.unwrap() > 1000.0);
}

#[tokio::test]
async fn only_finished_runs_can_be_read() {
    let dir = TempDir::new().unwrap();
    let (store, clock) = (storage(&dir).await, Arc::new(TestClock::new()));
    let service = service(&store, &clock).await;
    let short = finished(&service, &clock, 20).await;
    assert_eq!(running::route(&store, short, false).await.unwrap().state, RouteState::EndsOnly);
    clock.advance(60);
    let open = service.start(0, None).await.unwrap().session_id;
    assert_eq!(running::list(&store, None).await.unwrap().items.len(), 1);
    for id in [open, Uuid::nil()] {
        assert_eq!(refusal(running::get(&store, id).await), "not found");
        assert_eq!(refusal(running::route(&store, id, true).await), "not found");
        assert_eq!(refusal(running::delete_route(&store, id, NOW).await), "not found");
        let request = req(json!({ "id": id }));
        assert_eq!(
            refusal(activity_delete(&store, &at("2027-01-16T07:00", HOME), request).await),
            "not found"
        );
    }
    assert_eq!(refusal(running::list(&store, Some("x")).await), "cursor/invalid");
}

#[tokio::test]
async fn runs_are_listed_in_pages() {
    let dir = TempDir::new().unwrap();
    let (store, clock) = (storage(&dir).await, Arc::new(TestClock::new()));
    let service = service(&store, &clock).await;
    let mut all = Vec::new();
    for _ in 0..23 {
        all.insert(0, finished(&service, &clock, 1).await);
        clock.advance(60);
    }
    let first = running::list(&store, None).await.unwrap();
    let second = running::list(&store, first.next_cursor.as_deref()).await.unwrap();
    assert_eq!((first.items.len(), second.items.len(), second.next_cursor), (20, 3, None));
    let found: Vec<_> = first.items.iter().chain(&second.items).map(|run| run.session_id).collect();
    assert_eq!(found, all);
}

#[tokio::test]
async fn deleting_a_run_removes_everything_below_it() {
    let dir = TempDir::new().unwrap();
    let (store, clock) = (storage(&dir).await, Arc::new(TestClock::new()));
    let service = service(&store, &clock).await;
    let now = at("2027-01-16T07:00", HOME);
    let id = finished(&service, &clock, 400).await;
    let words = json!({ "id": id, "title": "Evening", "notes": null, "activityType": "RUNNING",
        "startedAtMs": NOW, "utcOffsetMinutes": 420, "activeMs": 400_000,
        "distanceM": store.activity(id).await.unwrap().distance_m });
    assert_eq!(
        activity_update(&store, &now, req(words)).await.unwrap().activity.title.as_deref(),
        Some("Evening")
    );
    activity_delete(&store, &now, req(json!({ "id": id }))).await.unwrap();
    // Discarding does the same.
    let id = service.start(0, None).await.unwrap().session_id;
    clock.advance(60);
    run_for(&service, &clock, id, 400, 0.0).await;
    service.command(id, RunCommand::Discard).await.unwrap();
    for table in ["activity_sessions", "running_sessions", "route_points", "run_splits"] {
        assert_eq!(count(&store, table).await, 0, "{table}");
    }
}

#[tokio::test]
async fn a_forgotten_run_is_paused_after_a_day() {
    let dir = TempDir::new().unwrap();
    let (store, clock) = (storage(&dir).await, Arc::new(TestClock::new()));
    let service = service(&store, &clock).await;
    let id = service.start(0, None).await.unwrap().session_id;
    let mut run = service.current().await.unwrap();
    for _ in 0..24 * 60 {
        clock.advance(60);
        run = service.append(id, &[]).await.unwrap();
    }
    assert_eq!((run.state, run.active_ms), (RunState::Paused, 24 * 3_600_000));
    assert_eq!(refusal(service.command(id, RunCommand::Resume).await), "run/tooLong");
    service.command(id, RunCommand::Finish).await.unwrap();
}

async fn planned(store: &Storage, now: &Now) -> fitness_contracts::OccurrenceRef {
    let plan = json!({ "id": null, "title": "Easy run", "activityType": "RUNNING", "routineId": null,
        "isRestDay": false, "startDate": "2027-01-15", "endDate": null, "localTime": "07:00",
        "weekdays": [1, 2, 3, 4, 5, 6, 7], "plannedMinutes": 30, "reminderMinutesBefore": null });
    plans::schedule_save(store, now, req(plan)).await.unwrap();
    today(store, now).await.0
}

async fn today(store: &Storage, now: &Now) -> (fitness_contracts::OccurrenceRef, OccurrenceStatus) {
    let request = req(json!({ "fromDate": "2027-01-15", "toDate": "2027-01-15" }));
    let plan = plans::plan_get(store, now, request).await.unwrap();
    let workout = plan.days[0].workouts[0].clone();
    (workout.occurrence, workout.status)
}

#[tokio::test]
async fn a_planned_run_follows_its_plan() {
    let dir = TempDir::new().unwrap();
    let (store, clock) = (storage(&dir).await, Arc::new(TestClock::new()));
    let service = service(&store, &clock).await;
    // The clock of the tests stands at 15:00 on this day.
    let now = Now::read(&*clock, 1, jiff::tz::TimeZone::get(HOME).unwrap());
    let occurrence = planned(&store, &now).await;
    let run = service.start(420, Some((&now, occurrence.clone()))).await.unwrap();
    assert_eq!(today(&store, &now).await.1, OccurrenceStatus::InProgress);
    // A timer cannot be opened beside it, and the other way round.
    let timer =
        json!({ "activityType": "OTHER", "title": null, "occurrence": null, "utcOffsetMinutes": 420 });
    assert_eq!(refusal(workouts::timer_start(&store, &now, req(timer.clone())).await), "activity/open");
    service.command(run.session_id, RunCommand::Discard).await.unwrap();
    let open = workouts::timer_start(&store, &now, req(timer)).await.unwrap().session_id;
    assert_eq!(refusal(service.start(420, None).await), "activity/open");
    workouts::session_discard(&store, &now, req(json!({ "sessionId": open }))).await.unwrap();

    let run = service.start(420, Some((&now, occurrence.clone()))).await.unwrap();
    run_for(&service, &clock, run.session_id, 5, 0.0).await;
    service.command(run.session_id, RunCommand::Finish).await.unwrap();
    assert_eq!(today(&store, &now).await.1, OccurrenceStatus::Done);
    assert_eq!(store.activity(run.session_id).await.unwrap().title.as_deref(), Some("Easy run"));
    let unknown = fitness_contracts::OccurrenceRef { schedule_id: Uuid::nil(), ..occurrence };
    assert_eq!(refusal(service.start(420, Some((&now, unknown))).await), "not found");
    assert!(service.current().await.is_none());
}
