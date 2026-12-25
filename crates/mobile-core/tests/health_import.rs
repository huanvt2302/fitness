#![allow(clippy::unwrap_used, clippy::expect_used)]
mod common;

use std::sync::Mutex;

use async_trait::async_trait;
use common::{NOW, storage};
use fitness_contracts::{ActivityDto, ListActivitiesRequest, SourceKind, SyncResult};
use fitness_domain::{ActivityType, DataSource, NewActivity, health::ExternalExercise};
use fitness_mobile_core::{
    Storage,
    health::{Changes, HealthError, HealthSource, RangePage, sync},
};
use tempfile::TempDir;

/// Behaves like Health Connect: a list of records, a change log and tokens.
#[derive(Default)]
struct Fake(Mutex<State>);

#[derive(Default)]
struct State {
    records: Vec<ExternalExercise>,
    log: Vec<Change>,
    expired: bool,
    fail_after_first_page: bool,
}

#[derive(Clone)]
enum Change {
    Put(ExternalExercise),
    Delete(String),
}

impl Fake {
    fn put(&self, record: ExternalExercise) {
        let mut s = self.0.lock().unwrap();
        s.records.retain(|r| r.external_id != record.external_id);
        s.records.push(record.clone());
        s.log.push(Change::Put(record));
    }
    fn delete(&self, id: &str) {
        let mut s = self.0.lock().unwrap();
        s.records.retain(|r| r.external_id != id);
        s.log.push(Change::Delete(id.into()));
    }
}

#[async_trait]
impl HealthSource for Fake {
    async fn new_token(&self) -> Result<String, HealthError> {
        let mut s = self.0.lock().unwrap();
        s.expired = false;
        Ok(s.log.len().to_string())
    }
    async fn range(&self, from: i64, to: i64, page: Option<String>) -> Result<RangePage, HealthError> {
        let s = self.0.lock().unwrap();
        let start: usize = page.map_or(0, |p| p.parse().unwrap());
        if start > 0 && s.fail_after_first_page {
            return Err(HealthError::Failed);
        }
        let found: Vec<_> =
            s.records.iter().filter(|r| r.start_ms >= from && r.start_ms <= to).cloned().collect();
        let records: Vec<_> = found.iter().skip(start).take(2).cloned().collect();
        let end = start + records.len();
        Ok(RangePage { records, next_page: (end < found.len()).then(|| end.to_string()) })
    }
    async fn changes(&self, token: &str) -> Result<Changes, HealthError> {
        let s = self.0.lock().unwrap();
        if s.expired {
            return Ok(Changes::Expired);
        }
        let start: usize = token.parse().unwrap();
        let (mut upserted, mut deleted) = (vec![], vec![]);
        for change in s.log.iter().skip(start).take(2) {
            match change.clone() {
                Change::Put(r) => upserted.push(r),
                Change::Delete(id) => deleted.push(id),
            }
        }
        let next = (start + 2).min(s.log.len());
        Ok(Changes::Page { upserted, deleted, next_token: next.to_string(), has_more: next < s.log.len() })
    }
}

/// A synthetic 30-minute run that began the given number of hours ago.
fn run(id: &str, hours_ago: i64) -> ExternalExercise {
    let start_ms = NOW - hours_ago * 3_600_000;
    ExternalExercise {
        external_id: id.into(),
        source_package: "test.watch".into(),
        source_device: None,
        activity_type: ActivityType::Running,
        title: None,
        start_ms,
        end_ms: start_ms + 1_800_000,
        utc_offset_minutes: 420,
        modified_ms: 1,
        distance_m: Some(5000.0),
        avg_heart_rate_bpm: None,
    }
}

async fn list(store: &Storage) -> Vec<ActivityDto> {
    let request =
        ListActivitiesRequest { from_date: "2020-01-01".into(), to_date: "2030-01-01".into(), cursor: None };
    store.list_activities(&request).await.unwrap().items
}

fn counted(items: &[ActivityDto]) -> usize {
    items.iter().filter(|a| a.superseded_by.is_none()).count()
}

#[tokio::test]
async fn three_imports_leave_one_copy() {
    let dir = TempDir::new().unwrap();
    let (store, fake) = (storage(&dir).await, Fake::default());
    for n in 0..5 {
        fake.put(run(&format!("r{n}"), 10 + n * 24));
    }
    assert_eq!(sync(&store, &fake, NOW).await.unwrap().added, 5);
    for _ in 0..2 {
        assert_eq!(sync(&store, &fake, NOW).await.unwrap(), SyncResult::default());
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
    sync(&store, &fake, NOW).await.unwrap();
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
    sync(&store, &fake, NOW).await.unwrap();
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
    let result = sync(&store, &fake, NOW).await.unwrap();
    assert_eq!((result.updated, result.removed), (1, 2));
    let items = list(&store).await;
    assert_eq!(items.len(), 2);
    assert_eq!(items[0].distance_m, Some(5100.0));
    // A session with the user's notes stays, without its source.
    assert_eq!((items[1].id, items[1].source_app.as_deref()), (kept, None));
}

#[tokio::test]
async fn an_expired_token_rereads_without_duplicates() {
    let dir = TempDir::new().unwrap();
    let (store, fake) = (storage(&dir).await, Fake::default());
    fake.put(run("a", 5));
    sync(&store, &fake, NOW).await.unwrap();
    let later = NOW + 40 * 24 * 3_600_000;
    let mut recent = run("b", 5);
    recent.start_ms += later - NOW;
    recent.end_ms += later - NOW;
    fake.put(recent);
    fake.0.lock().unwrap().expired = true;
    assert_eq!(sync(&store, &fake, later).await.unwrap().added, 1);
    // The older record is outside the readable period and must not be treated as deleted.
    assert_eq!(list(&store).await.len(), 2);
    assert_eq!(sync(&store, &fake, later).await.unwrap(), SyncResult::default());
}

#[tokio::test]
async fn a_failed_read_changes_nothing() {
    let dir = TempDir::new().unwrap();
    let (store, fake) = (storage(&dir).await, Fake::default());
    for n in 0..5 {
        fake.put(run(&format!("r{n}"), 10 + n * 24));
    }
    fake.0.lock().unwrap().fail_after_first_page = true;
    assert!(sync(&store, &fake, NOW).await.is_err());
    assert!(list(&store).await.is_empty());
    fake.0.lock().unwrap().fail_after_first_page = false;
    assert_eq!(sync(&store, &fake, NOW).await.unwrap().added, 5);
}

#[tokio::test]
async fn an_invalid_record_does_not_stop_the_others() {
    let dir = TempDir::new().unwrap();
    let (store, fake) = (storage(&dir).await, Fake::default());
    let mut broken = run("bad", 5);
    broken.end_ms = broken.start_ms - 1;
    fake.put(broken);
    fake.put(run("good", 30));
    let result = sync(&store, &fake, NOW).await.unwrap();
    assert_eq!((result.added, result.skipped), (1, 1));
}

#[tokio::test]
async fn the_same_run_from_two_sources_counts_once() {
    let dir = TempDir::new().unwrap();
    let (store, fake) = (storage(&dir).await, Fake::default());
    fake.put(run("phone", 5));
    let mut watch = run("watch", 5);
    watch.start_ms += 60_000;
    watch.avg_heart_rate_bpm = Some(150);
    fake.put(watch);
    sync(&store, &fake, NOW).await.unwrap();
    let items = list(&store).await;
    assert_eq!((items.len(), counted(&items)), (2, 1));
    let winner = items.iter().find(|a| a.superseded_by.is_none()).unwrap();
    assert_eq!(winner.avg_heart_rate_bpm, Some(150));
    // Deleting the winner brings the other one back into the totals.
    fake.delete("watch");
    sync(&store, &fake, NOW).await.unwrap();
    let items = list(&store).await;
    assert_eq!((items.len(), counted(&items)), (1, 1));
}

#[tokio::test]
async fn an_own_recording_is_preferred() {
    let dir = TempDir::new().unwrap();
    let (store, fake) = (storage(&dir).await, Fake::default());
    let external = run("watch", 5);
    let own = store
        .create_activity(
            NewActivity {
                activity_type: ActivityType::Running,
                source: DataSource::Gps,
                title: None,
                started_at_ms: external.start_ms,
                ended_at_ms: external.end_ms,
                utc_offset_minutes: 420,
                active_ms: 1_800_000,
                distance_m: None,
                avg_heart_rate_bpm: None,
                notes: None,
            },
            NOW,
        )
        .await
        .unwrap();
    fake.put(external);
    sync(&store, &fake, NOW).await.unwrap();
    let items = list(&store).await;
    let imported = items.iter().find(|a| a.id != own.id).unwrap();
    assert_eq!(imported.superseded_by, Some(own.id));
}
