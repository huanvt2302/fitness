#![allow(clippy::unwrap_used, clippy::expect_used)]
mod common;

use common::{
    NOW,
    health::{Fake, HOUR, import, import_at, list, run},
    storage,
};
use fitness_contracts::{HealthStepsRequest, SourceKind, SyncResult};
use fitness_domain::health::HealthType;
use fitness_mobile_core::{health::steps, overlap::origin};
use tempfile::TempDir;

const DAY: i64 = 24 * HOUR;

#[tokio::test]
async fn three_imports_leave_one_copy() {
    let dir = TempDir::new().unwrap();
    let (store, fake) = (storage(&dir).await, Fake::default());
    for n in 0..5 {
        fake.put(run(&format!("r{n}"), 10 + n * 24));
    }
    assert_eq!(import(&store, &fake).await.unwrap().added, 5);
    for _ in 0..2 {
        let again = SyncResult { unchanged: 5, ..Default::default() };
        assert_eq!(import(&store, &fake).await.unwrap(), again);
    }
    let items = list(&store).await;
    assert_eq!(items.len(), 5);
    assert_eq!(items[0].source_app.as_deref(), Some("test.watch"));
    assert_eq!(items[0].source, SourceKind::HealthConnect);
}

#[tokio::test]
async fn missing_metrics_stay_missing() {
    let dir = TempDir::new().unwrap();
    let (store, fake) = (storage(&dir).await, Fake::default());
    let mut record = run("a", 5);
    record.distance_m = None;
    fake.put(record);
    import(&store, &fake).await.unwrap();
    let items = list(&store).await;
    assert_eq!((items[0].distance_m, items[0].avg_heart_rate_bpm), (None, None));
}

#[tokio::test]
async fn updates_and_deletions_are_followed() {
    let dir = TempDir::new().unwrap();
    let (store, fake) = (storage(&dir).await, Fake::default());
    for (id, hours) in [("a", 5), ("b", 30), ("c", 60)] {
        fake.put(run(id, hours));
    }
    import(&store, &fake).await.unwrap();
    let kept = list(&store).await[2].id;
    sqlx::query("UPDATE activity_sessions SET notes = 'mine' WHERE id = ?")
        .bind(kept.to_string())
        .execute(store.writer())
        .await
        .unwrap();
    let mut changed = run("a", 5);
    (changed.modified_ms, changed.distance_m) = (2, Some(5100.0));
    fake.put(changed);
    fake.delete("b");
    fake.delete("c");
    let result = import(&store, &fake).await.unwrap();
    assert_eq!((result.updated, result.removed), (1, 1));
    let items = list(&store).await;
    assert_eq!(items.len(), 2);
    assert_eq!(items[0].distance_m, Some(5100.0));
    // A session with the user's notes stays, and its origin says that the source deleted it.
    assert_eq!((items[1].id, items[1].source_app.as_deref()), (kept, Some("test.watch")));
    let from = origin(&store, kept).await.unwrap().imported.unwrap();
    assert!(from.removed_at_source);
}

#[tokio::test]
async fn an_expired_token_rereads_without_duplicates() {
    let dir = TempDir::new().unwrap();
    let (store, fake) = (storage(&dir).await, Fake::default());
    fake.put(run("a", 5));
    import(&store, &fake).await.unwrap();
    let later = NOW + 40 * 24 * 3_600_000;
    let mut recent = run("b", 5);
    recent.start_ms += later - NOW;
    recent.end_ms += later - NOW;
    fake.put(recent);
    fake.state().expired = true;
    assert_eq!(import_at(&store, &fake, later).await.unwrap().added, 1);
    // The older record is outside the readable period and must not be treated as deleted.
    assert_eq!(list(&store).await.len(), 2);
    let again = SyncResult { unchanged: 1, ..Default::default() };
    assert_eq!(import_at(&store, &fake, later).await.unwrap(), again);
}

#[tokio::test]
async fn a_failed_read_changes_nothing() {
    let dir = TempDir::new().unwrap();
    let (store, fake) = (storage(&dir).await, Fake::default());
    for n in 0..5 {
        fake.put(run(&format!("r{n}"), 10 + n * 24));
    }
    fake.state().fail_after_first_page = true;
    assert!(import(&store, &fake).await.is_err());
    assert!(list(&store).await.is_empty());
    fake.state().fail_after_first_page = false;
    assert_eq!(import(&store, &fake).await.unwrap().added, 5);
}

#[tokio::test]
async fn an_invalid_record_does_not_stop_the_others() {
    let dir = TempDir::new().unwrap();
    let (store, fake) = (storage(&dir).await, Fake::default());
    let mut broken = run("bad", 5);
    broken.end_ms = broken.start_ms - 1;
    fake.put(broken);
    fake.put(run("good", 30));
    let result = import(&store, &fake).await.unwrap();
    assert_eq!((result.added, result.skipped), (1, 1));
}

#[tokio::test]
async fn values_that_a_watch_adds_later_are_found_for_a_week() {
    let dir = TempDir::new().unwrap();
    let (store, fake) = (storage(&dir).await, Fake::default());
    for (id, days) in [("new", 6), ("old", 8)] {
        fake.put(run(id, days * 24));
    }
    import(&store, &fake).await.unwrap();
    for (id, days) in [("new", 6), ("old", 8)] {
        let mut late = run(id, days * 24);
        late.avg_heart_rate_bpm = Some(140);
        fake.put_quietly(late);
    }
    assert_eq!(import(&store, &fake).await.unwrap().updated, 1);
    let rates: Vec<_> = list(&store).await.iter().map(|a| a.avg_heart_rate_bpm).collect();
    assert_eq!(rates, [Some(140), None]);
    // First 30 days, and then only 7 with the changes.
    assert_eq!(fake.state().ranges, [NOW - 30 * DAY, NOW - 7 * DAY]);
}

#[tokio::test]
async fn taking_a_permission_away_keeps_values_and_giving_it_reads_everything() {
    let dir = TempDir::new().unwrap();
    let (store, fake) = (storage(&dir).await, Fake::default());
    fake.state().granted.remove(&HealthType::HeartRate);
    let mut record = run("a", 20 * 24);
    record.avg_heart_rate_bpm = Some(150);
    fake.put(record.clone());
    import(&store, &fake).await.unwrap();
    assert_eq!(list(&store).await[0].avg_heart_rate_bpm, None);

    fake.state().granted.insert(HealthType::HeartRate);
    fake.state().granted.remove(&HealthType::Distance);
    assert_eq!(import(&store, &fake).await.unwrap().updated, 1);
    let item = &list(&store).await[0];
    assert_eq!((item.avg_heart_rate_bpm, item.distance_m), (Some(150), Some(5000.0)));
    assert_eq!(fake.state().ranges, [NOW - 30 * DAY; 2]);

    // An allowed value that the source no longer has is gone.
    fake.state().granted.insert(HealthType::Distance);
    (record.distance_m, record.modified_ms) = (None, 2);
    fake.put(record);
    import(&store, &fake).await.unwrap();
    assert_eq!(list(&store).await[0].distance_m, None);
}

#[tokio::test]
async fn an_emptied_health_connect_deletes_nothing() {
    let dir = TempDir::new().unwrap();
    let (store, fake) = (storage(&dir).await, Fake::default());
    fake.put(run("a", 5));
    fake.put(run("b", 50));
    fake.state().steps = vec![("2027-01-14".into(), 900)];
    import(&store, &fake).await.unwrap();
    {
        let mut state = fake.state();
        (state.records, state.steps, state.expired) = (vec![], vec![], true);
    }
    assert_eq!(import(&store, &fake).await.unwrap(), SyncResult::default());
    assert_eq!(list(&store).await.len(), 2);
    let days = HealthStepsRequest { from_date: "2027-01-01".into(), to_date: "2027-01-31".into() };
    assert_eq!(steps(&store, days).await.unwrap().len(), 1);
    // With one session left, the missing one was deleted.
    fake.put(run("b", 50));
    fake.state().expired = true;
    assert_eq!(import(&store, &fake).await.unwrap().removed, 1);
}

#[tokio::test]
async fn a_full_reading_leaves_the_edge_of_the_period_alone() {
    let dir = TempDir::new().unwrap();
    let (store, fake) = (storage(&dir).await, Fake::default());
    fake.put(run("edge", 30 * 24 - 12));
    fake.put(run("a", 5));
    import(&store, &fake).await.unwrap();
    fake.state().records.retain(|r| r.external_id == "a");
    fake.state().expired = true;
    assert_eq!(import(&store, &fake).await.unwrap().removed, 0);
    assert_eq!(list(&store).await.len(), 2);
}

#[tokio::test]
async fn sessions_deleted_here_or_older_than_known_or_in_the_future_change_nothing() {
    let dir = TempDir::new().unwrap();
    let (store, fake) = (storage(&dir).await, Fake::default());
    let mut a = run("a", 5);
    a.modified_ms = 5;
    fake.put(a.clone());
    fake.put(run("b", 30));
    let mut future = run("c", 0);
    (future.start_ms, future.end_ms) = (NOW - HOUR, NOW + 25 * HOUR);
    fake.put(future);
    let first = import(&store, &fake).await.unwrap();
    assert_eq!((first.added, first.skipped), (2, 1));

    (a.modified_ms, a.distance_m) = (4, Some(1.0));
    fake.put(a);
    import(&store, &fake).await.unwrap();
    let items = list(&store).await;
    assert_eq!(items[0].distance_m, Some(5000.0));

    let now = common::at("2027-01-15T15:00", "Asia/Ho_Chi_Minh");
    let request = common::req(serde_json::json!({ "id": items[1].id }));
    fitness_mobile_core::activities::activity_delete(&store, &now, request).await.unwrap();
    fake.state().expired = true;
    import(&store, &fake).await.unwrap();
    assert_eq!(list(&store).await.len(), 1);
}

#[tokio::test]
async fn steps_are_the_totals_of_health_connect() {
    let dir = TempDir::new().unwrap();
    let (store, fake) = (storage(&dir).await, Fake::default());
    let request = |from: &str, to: &str| HealthStepsRequest { from_date: from.into(), to_date: to.into() };
    let day = |day: &str, steps| (day.to_owned(), steps);
    fake.state().steps = vec![day("2027-01-13", 100), day("2027-01-14", 200)];
    import(&store, &fake).await.unwrap();
    fake.state().steps = vec![day("2027-01-14", 250), day("2027-01-15", 10)];
    import(&store, &fake).await.unwrap();
    let days = steps(&store, request("2026-01-15", "2027-01-15")).await.unwrap();
    let days: Vec<_> = days.iter().map(|d| (d.local_date.as_str(), d.steps)).collect();
    assert_eq!(days, [("2027-01-15", 10), ("2027-01-14", 250)]);
    assert!(steps(&store, request("2026-01-14", "2027-01-15")).await.is_err());
    assert!(steps(&store, request("2027-1-1", "2027-01-15")).await.is_err());
}
