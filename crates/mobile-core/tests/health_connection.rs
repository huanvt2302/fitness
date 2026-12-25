#![allow(clippy::unwrap_used, clippy::expect_used)]
mod common;

use common::{
    NOW,
    health::{Fake, HOUR, import, list, run},
    refusal, storage,
};
use fitness_contracts::{
    DeviceKind, HealthAvailability, HealthDataType, HealthLink, HealthStatus, SyncResult,
};
use fitness_domain::health::HealthType;
use fitness_mobile_core::{
    CoreError, Storage,
    health::{HealthError, connect, disconnect, status, sync},
    overlap::origin,
};
use sqlx::Connection;
use tempfile::TempDir;

async fn state(store: &Storage, granted: &[HealthDataType]) -> HealthStatus {
    status(store, HealthAvailability::Available, granted.to_vec()).await.unwrap()
}

#[tokio::test]
async fn only_exercise_or_steps_connect() {
    let dir = TempDir::new().unwrap();
    let (store, fake) = (storage(&dir).await, Fake::default());
    connect(&store, &[HealthDataType::Distance, HealthDataType::HeartRate]).await.unwrap();
    assert_eq!(state(&store, &[HealthDataType::Exercise]).await.link, HealthLink::NotConnected);
    assert_eq!(sync(&store, &fake, NOW, true).await.unwrap(), None);
    assert_eq!(refusal(sync(&store, &fake, NOW, false).await), "healthConnect/notConnected");
    connect(&store, &[HealthDataType::Steps]).await.unwrap();
    assert_eq!(state(&store, &[HealthDataType::Steps]).await.link, HealthLink::Connected);
    assert_eq!(state(&store, &[HealthDataType::Distance]).await.link, HealthLink::NeedsPermission);
}

#[tokio::test]
async fn automatic_imports_wait_for_15_minutes() {
    let dir = TempDir::new().unwrap();
    let (store, fake) = (storage(&dir).await, Fake::default());
    connect(&store, &[HealthDataType::Exercise]).await.unwrap();
    let minutes = |n: i64| NOW + n * 60_000;
    assert_eq!(sync(&store, &fake, NOW, true).await.unwrap(), Some(SyncResult::default()));
    assert_eq!(sync(&store, &fake, minutes(14), true).await.unwrap(), None);
    // The person can always ask. That counts as an import too.
    assert!(sync(&store, &fake, minutes(14), false).await.unwrap().is_some());
    assert_eq!(sync(&store, &fake, minutes(28), true).await.unwrap(), None);
    assert!(sync(&store, &fake, minutes(29), true).await.unwrap().is_some());
    // The phone's clock was set back.
    assert!(sync(&store, &fake, NOW - HOUR, true).await.unwrap().is_some());
}

#[tokio::test]
async fn a_failure_is_remembered_until_an_import_ends_well() {
    let dir = TempDir::new().unwrap();
    let (store, fake) = (storage(&dir).await, Fake::default());
    for n in 0..5 {
        fake.put(run(&format!("r{n}"), 10 + n * 24));
    }
    fake.state().fail_after_first_page = true;
    assert!(import(&store, &fake).await.is_err());
    let failed = state(&store, &[HealthDataType::Exercise]).await;
    assert_eq!((failed.last_sync_failed, failed.last_sync_ms), (true, None));
    fake.state().fail_after_first_page = false;
    import(&store, &fake).await.unwrap();
    let done = state(&store, &[HealthDataType::Exercise]).await;
    assert_eq!((done.last_sync_failed, done.last_sync_ms), (false, Some(NOW)));
}

#[tokio::test]
async fn without_a_permission_nothing_is_read_and_nothing_is_lost() {
    let dir = TempDir::new().unwrap();
    let (store, fake) = (storage(&dir).await, Fake::default());
    fake.put(run("a", 5));
    import(&store, &fake).await.unwrap();
    fake.state().granted.clear();
    let refused = import(&store, &fake).await;
    assert!(matches!(refused, Err(CoreError::Health(HealthError::PermissionDenied))));
    assert_eq!(list(&store).await.len(), 1);
    // Allowed again: everything is read, because changes may be missing.
    fake.state().granted = [HealthType::Exercise].into();
    import(&store, &fake).await.unwrap();
    assert_eq!(fake.state().ranges.len(), 2);
    assert_eq!(fake.state().change_pages, 0);
    // Steps alone are enough.
    fake.state().granted = [HealthType::Steps].into();
    assert_eq!(import(&store, &fake).await.unwrap(), SyncResult::default());
}

#[tokio::test]
async fn sources_are_shown_with_their_newest_device() {
    let dir = TempDir::new().unwrap();
    let (store, fake) = (storage(&dir).await, Fake::default());
    for (id, app, hours, device, kind) in [
        ("1", "test.a", 90, "Old", "OTHER"),
        ("2", "test.a", 40, "Test Watch", "WATCH"),
        ("3", "test.b", 10, "Test Phone", "SOMETHING_NEW"),
    ] {
        let mut record = run(id, hours);
        record.source_package = app.into();
        record.source_name = (app == "test.a").then(|| "App A".into());
        (record.source_device, record.source_device_kind) = (Some(device.into()), Some(kind.into()));
        fake.put(record);
    }
    import(&store, &fake).await.unwrap();
    let status = state(&store, &[HealthDataType::Exercise]).await;
    let shown: Vec<_> = status
        .sources
        .iter()
        .map(|s| (s.name.as_str(), s.device.as_deref(), s.device_kind, s.sessions))
        .collect();
    let watch = Some(DeviceKind::Watch);
    assert_eq!(shown, [("test.b", Some("Test Phone"), None, 1), ("App A", Some("Test Watch"), watch, 2)]);
    assert_eq!(status.imported_sessions, 3);
}

#[tokio::test]
async fn disconnecting_keeps_or_deletes_what_was_imported() {
    let dir = TempDir::new().unwrap();
    let (store, fake) = (storage(&dir).await, Fake::default());
    fake.put(run("a", 5));
    fake.put(run("b", 50));
    fake.state().steps = vec![("2027-01-14".into(), 900)];
    import(&store, &fake).await.unwrap();
    disconnect(&store, false).await.unwrap();
    let kept = state(&store, &[HealthDataType::Exercise]).await;
    assert_eq!(kept.link, HealthLink::NotConnected);
    assert_eq!((kept.imported_sessions, kept.imported_step_days, kept.last_sync_ms), (2, 1, Some(NOW)));
    // Later, without a connection, the rest can still be deleted.
    disconnect(&store, true).await.unwrap();
    let empty = state(&store, &[]).await;
    assert_eq!((empty.imported_sessions, empty.imported_step_days, empty.last_sync_ms), (0, 0, None));
    assert!(empty.sources.is_empty() && list(&store).await.is_empty());
    // Connecting again brings back what the other apps still have.
    assert_eq!(import(&store, &fake).await.unwrap().added, 2);
}

#[tokio::test]
async fn disconnecting_stops_a_running_import_and_a_second_one_is_refused() {
    let dir = TempDir::new().unwrap();
    let (store, fake) = (storage(&dir).await, Fake::default());
    fake.state().hold_steps = true;
    fake.state().steps = vec![("2027-01-14".into(), 900)];
    connect(&store, &[HealthDataType::Exercise]).await.unwrap();
    let first = sync(&store, &fake, NOW, false);
    let meanwhile = async {
        fake.waiting.notified().await;
        assert_eq!(refusal(sync(&store, &fake, NOW, false).await), "healthConnect/running");
        assert_eq!(sync(&store, &fake, NOW, true).await.unwrap(), None);
        disconnect(&store, true).await.unwrap();
        fake.go.notify_one();
    };
    let (stopped, ()) = tokio::join!(first, meanwhile);
    assert_eq!(stopped.unwrap(), None);
    let after = state(&store, &[HealthDataType::Steps]).await;
    assert_eq!((after.link, after.imported_step_days), (HealthLink::NotConnected, 0));
}

/// Data of the first version, which had one row for each import and a token for each type.
#[tokio::test]
async fn an_older_database_keeps_its_imports_and_its_connection() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join(format!("account-{}.db", common::ACCOUNT));
    let mut db =
        sqlx::SqliteConnection::connect(&format!("sqlite://{}?mode=rwc", path.display())).await.unwrap();
    let mut older = sqlx::migrate::Migrator::new(std::path::Path::new("migrations")).await.unwrap();
    older.migrations.to_mut().retain(|migration| migration.version < 5);
    older.run(&mut db).await.unwrap();
    let (kept, orphan) = (uuid::Uuid::from_u128(5), uuid::Uuid::from_u128(6));
    for id in [kept, orphan] {
        sqlx::query(
            "INSERT INTO activity_sessions (id, activity_type, source, status, started_at_ms, ended_at_ms,
               utc_offset_minutes, local_date, active_ms, notes, created_at_ms, updated_at_ms)
             VALUES (?1, 'RUNNING', 'HEALTH_CONNECT', 'COMPLETED', ?2, ?2 + 1800000, 420, '2027-01-15', 1800000,
               'Mine', 7, 7)",
        )
        .bind(id.to_string())
        .bind(NOW - 5 * HOUR)
        .execute(&mut db)
        .await
        .unwrap();
    }
    sqlx::query(
        "INSERT INTO imported_health_records (external_id, record_type, source_package, session_id, start_ms,
           end_ms, payload_json, external_modified_ms, imported_at_ms)
         VALUES ('a', 'EXERCISE', 'test.watch', ?1, ?2, ?2 + 1800000, '{}', 1, 8)",
    )
    .bind(kept.to_string())
    .bind(NOW - 5 * HOUR)
    .execute(&mut db)
    .await
    .unwrap();
    sqlx::query("INSERT INTO health_sync_state VALUES ('EXERCISE', 'old', 8, 9, NULL)")
        .execute(&mut db)
        .await
        .unwrap();
    db.close().await.unwrap();

    let store = storage(&dir).await;
    let status = state(&store, &[HealthDataType::Exercise]).await;
    assert_eq!((status.link, status.last_sync_ms), (HealthLink::Connected, Some(9)));
    assert_eq!((status.imported_sessions, status.sources.len()), (2, 1));
    // The first version forgot where a session with notes came from when its source deleted it.
    let from = origin(&store, orphan).await.unwrap().imported.unwrap();
    assert_eq!((from.app.as_str(), from.imported_at_ms, from.removed_at_source), ("Health Connect", 7, true));
    let fake = Fake::default();
    fake.put(run("a", 5));
    let again = import(&store, &fake).await.unwrap();
    assert_eq!((again.added, again.updated), (0, 1));
    assert_eq!(fake.state().ranges.len(), 1);
}
