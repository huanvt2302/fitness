#![allow(clippy::unwrap_used, clippy::expect_used)]
mod common;

use common::{ACCOUNT, NOW, storage};
use fitness_contracts::{ErrorCode, IpcError, ListActivitiesRequest};
use fitness_domain::{ActivityType, DataSource, NewActivity};
use fitness_mobile_core::{CoreError, Storage};
use tempfile::TempDir;
use uuid::Uuid;

fn activity(minutes_ago: i64) -> NewActivity {
    let end = NOW - minutes_ago * 60_000;
    NewActivity {
        activity_type: ActivityType::Gym,
        source: DataSource::Manual,
        title: Some("Test".into()),
        started_at_ms: end - 60_000,
        ended_at_ms: end,
        utc_offset_minutes: 420,
        active_ms: 60_000,
        distance_m: None,
        avg_heart_rate_bpm: None,
        notes: None,
    }
}

fn all(cursor: Option<String>) -> ListActivitiesRequest {
    ListActivitiesRequest { from_date: "2020-01-01".into(), to_date: "2030-01-01".into(), cursor }
}

#[tokio::test]
async fn records_survive_reopening() {
    let dir = TempDir::new().unwrap();
    let store = storage(&dir).await;
    let saved = store.create_activity(activity(0), NOW).await.unwrap();
    store.close().await;
    let page = storage(&dir).await.list_activities(&all(None)).await.unwrap();
    assert_eq!(page.items, [saved]);
    assert_eq!(page.items[0].distance_m, None);
}

#[tokio::test]
async fn accounts_are_separate() {
    let dir = TempDir::new().unwrap();
    let first = storage(&dir).await;
    let saved = first.create_activity(activity(0), NOW).await.unwrap();
    let second = Storage::open(dir.path(), Uuid::from_u128(2)).await.unwrap();
    assert!(second.list_activities(&all(None)).await.unwrap().items.is_empty());
    assert!(matches!(second.activity(saved.id).await, Err(CoreError::NotFound)));
}

#[tokio::test]
async fn an_older_database_is_migrated_and_kept() {
    let dir = TempDir::new().unwrap();
    let store = storage(&dir).await;
    let saved = store.create_activity(activity(0), NOW).await.unwrap();
    // Simulates a later release: the current migrator, plus one more step.
    let mut newer = sqlx::migrate::Migrator::new(std::path::Path::new("migrations")).await.unwrap();
    let mut steps = newer.migrations.to_vec();
    steps.push(sqlx::migrate::Migration::new(
        9999,
        "later".into(),
        sqlx::migrate::MigrationType::Simple,
        sqlx::SqlStr::from_static("ALTER TABLE activity_sessions ADD COLUMN later TEXT"),
        false,
    ));
    newer.migrations = steps.into();
    newer.run(store.writer()).await.unwrap();
    assert_eq!(store.schema_version().await.unwrap(), 9999);
    assert_eq!(store.activity(saved.id).await.unwrap(), saved);
    store.close().await;
    // An older app must refuse a newer database instead of damaging it.
    assert!(matches!(Storage::open(dir.path(), ACCOUNT).await, Err(CoreError::Migration(_))));
}

#[tokio::test]
async fn pages_have_no_gaps_or_repeats() {
    let dir = TempDir::new().unwrap();
    let store = storage(&dir).await;
    for n in 0..120 {
        // Pairs share a start time, so the ID must break the tie.
        store.create_activity(activity(n / 2), NOW).await.unwrap();
    }
    let (mut ids, mut cursor) = (Vec::new(), None);
    loop {
        let page = store.list_activities(&all(cursor)).await.unwrap();
        ids.extend(page.items.iter().map(|a| a.id));
        cursor = page.next_cursor;
        if cursor.is_none() {
            break;
        }
    }
    assert_eq!(ids.len(), 120);
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), 120);
}

#[tokio::test]
async fn bad_requests_are_refused() {
    let dir = TempDir::new().unwrap();
    let store = storage(&dir).await;
    let mut request = all(None);
    request.from_date = "yesterday".into();
    let error: IpcError = store.list_activities(&request).await.unwrap_err().into();
    assert_eq!((error.code, error.fields[0].field.as_str()), (ErrorCode::Validation, "fromDate"));
    assert!(store.list_activities(&all(Some("x".into()))).await.is_err());
}

#[tokio::test]
async fn full_storage_is_reported_and_recoverable() {
    let dir = TempDir::new().unwrap();
    let store = storage(&dir).await;
    sqlx::query("PRAGMA max_page_count = 1").execute(store.writer()).await.unwrap();
    let mut large = activity(0);
    large.notes = Some("n".repeat(2000));
    let mut failure = None;
    for _ in 0..50 {
        if let Err(e) = store.create_activity(large.clone(), NOW).await {
            failure = Some(IpcError::from(e));
            break;
        }
    }
    let failure = failure.expect("storage should fill up");
    assert_eq!((failure.code, failure.retryable), (ErrorCode::Storage, true));
    sqlx::query("PRAGMA max_page_count = 1000000").execute(store.writer()).await.unwrap();
    store.create_activity(large, NOW).await.unwrap();
}

#[tokio::test]
async fn the_reader_cannot_write() {
    let dir = TempDir::new().unwrap();
    let store = storage(&dir).await;
    assert!(sqlx::query("DELETE FROM activity_sessions").execute(store.reader()).await.is_err());
}
