#![allow(clippy::unwrap_used, clippy::expect_used)]
mod common;

use std::sync::Arc;

use common::{NOW, TestClock, storage};
use fitness_contracts::{RecoveryChoice, RunState};
use fitness_domain::fitness::recorder::Sample;
use fitness_mobile_core::{
    Clock, CoreError, Storage,
    runs::{RunCommand, RunService},
};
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
    let id = service.start(420).await.unwrap().session_id;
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
    service.start(0).await.unwrap();
    assert!(matches!(service.start(0).await, Err(CoreError::ConflictIn("activity", "open"))));
    assert!(matches!(service.append(Uuid::nil(), &[]).await, Err(CoreError::NotFound)));
}

#[tokio::test]
async fn a_lost_process_loses_no_saved_point() {
    let dir = TempDir::new().unwrap();
    let (store, clock) = (storage(&dir).await, Arc::new(TestClock::new()));
    let first = service(&store, &clock).await;
    let id = first.start(0).await.unwrap().session_id;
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

    let resumed = second.recover(id, RecoveryChoice::Resume).await.unwrap();
    assert_eq!((resumed.state, resumed.gap_ms), (RunState::Recording, 300_000));
    run_for(&second, &clock, id, 10, 5000.0).await;
    let done = second.command(id, RunCommand::Finish).await.unwrap();
    assert_eq!((done.active_ms, done.saved_points), (60_000, 60));
    // 147 m before the loss and 27 m after it. The jump between them is not counted.
    assert!((done.distance_m.unwrap() - 174.0).abs() < 1.0);
}

#[tokio::test]
async fn an_interrupted_run_can_be_saved_or_discarded() {
    for (choice, activities) in [(RecoveryChoice::Save, 1), (RecoveryChoice::Discard, 0)] {
        let dir = TempDir::new().unwrap();
        let (store, clock) = (storage(&dir).await, Arc::new(TestClock::new()));
        let first = service(&store, &clock).await;
        let id = first.start(0).await.unwrap().session_id;
        assert!(first.recover(id, choice).await.is_err());
        run_for(&first, &clock, id, 20, 0.0).await;
        drop(first);
        clock.advance(4000);
        let second = service(&store, &clock).await;
        second.recover(id, choice).await.unwrap();
        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM activity_sessions")
            .fetch_one(store.reader())
            .await
            .unwrap();
        assert_eq!(count, activities);
        assert_eq!(points(&store).await, activities * 20);
        if choice == RecoveryChoice::Save {
            assert_eq!(store.activity(id).await.unwrap().ended_at_ms, NOW + 20_000);
        }
        second.start(0).await.unwrap();
    }
}

#[tokio::test]
async fn subscribers_see_the_latest_state() {
    let dir = TempDir::new().unwrap();
    let (store, clock) = (storage(&dir).await, Arc::new(TestClock::new()));
    let service = service(&store, &clock).await;
    let mut progress = service.subscribe();
    let id = service.start(0).await.unwrap().session_id;
    run_for(&service, &clock, id, 5, 0.0).await;
    progress.changed().await.unwrap();
    assert_eq!(progress.borrow().as_ref().unwrap().saved_points, 5);
}
