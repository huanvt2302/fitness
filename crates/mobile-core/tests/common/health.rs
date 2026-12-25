//! A Health Connect with invented records only.

use std::sync::{Mutex, MutexGuard};

use async_trait::async_trait;
use fitness_contracts::{ActivityDto, ListActivitiesRequest, SyncResult};
use fitness_domain::{
    ActivityType,
    health::{ExternalExercise, HealthType},
};
use fitness_mobile_core::{
    CoreError, Storage,
    health::{Changes, Granted, HealthError, HealthSource, RangePage, StepDays, connect, sync},
};
use tokio::sync::Notify;

use super::NOW;

pub const HOUR: i64 = 3_600_000;

/// Behaves like Health Connect: a list of records, a change log and tokens.
pub struct Fake {
    state: Mutex<State>,
    /// Reading steps waits for this when `hold_steps` is set.
    pub go: Notify,
    pub waiting: Notify,
}

pub struct State {
    pub granted: Granted,
    pub records: Vec<ExternalExercise>,
    pub log: Vec<Change>,
    pub expired: bool,
    pub fail_after_first_page: bool,
    pub steps: Vec<(String, u32)>,
    pub hold_steps: bool,
    /// The begin of each period that was read, and the number of read change pages.
    pub ranges: Vec<i64>,
    pub change_pages: u32,
}

#[derive(Clone)]
pub enum Change {
    Put(ExternalExercise),
    Delete(String),
}

impl Default for Fake {
    fn default() -> Self {
        let state = State {
            granted: Granted::from([
                HealthType::Exercise,
                HealthType::Distance,
                HealthType::HeartRate,
                HealthType::Steps,
            ]),
            records: vec![],
            log: vec![],
            expired: false,
            fail_after_first_page: false,
            steps: vec![],
            hold_steps: false,
            ranges: vec![],
            change_pages: 0,
        };
        Self { state: Mutex::new(state), go: Notify::new(), waiting: Notify::new() }
    }
}

impl Fake {
    pub fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap()
    }
    pub fn put(&self, record: ExternalExercise) {
        self.put_quietly(record.clone());
        self.state().log.push(Change::Put(record));
    }
    /// A value that arrives without a change of the session, as watches write it.
    pub fn put_quietly(&self, record: ExternalExercise) {
        let mut s = self.state();
        s.records.retain(|r| r.external_id != record.external_id);
        s.records.push(record);
    }
    pub fn delete(&self, id: &str) {
        let mut s = self.state();
        s.records.retain(|r| r.external_id != id);
        s.log.push(Change::Delete(id.into()));
    }
}

/// Without a permission the platform does not send the value.
fn visible(mut record: ExternalExercise, granted: &Granted) -> ExternalExercise {
    record.distance_m = record.distance_m.filter(|_| granted.contains(&HealthType::Distance));
    record.avg_heart_rate_bpm =
        record.avg_heart_rate_bpm.filter(|_| granted.contains(&HealthType::HeartRate));
    record
}

#[async_trait]
impl HealthSource for Fake {
    async fn granted(&self) -> Result<Granted, HealthError> {
        Ok(self.state().granted.clone())
    }
    async fn new_token(&self) -> Result<String, HealthError> {
        let mut s = self.state();
        s.expired = false;
        Ok(s.log.len().to_string())
    }
    async fn range(&self, from: i64, to: i64, page: Option<String>) -> Result<RangePage, HealthError> {
        let mut s = self.state();
        let start: usize = page.map_or(0, |p| p.parse().unwrap());
        if start == 0 {
            s.ranges.push(from);
        } else if s.fail_after_first_page {
            return Err(HealthError::Failed);
        }
        let found: Vec<_> =
            s.records.iter().filter(|r| r.start_ms >= from && r.start_ms <= to).cloned().collect();
        let records: Vec<_> =
            found.iter().skip(start).take(2).map(|r| visible(r.clone(), &s.granted)).collect();
        let end = start + records.len();
        let next_page = (end < found.len()).then(|| end.to_string());
        Ok(RangePage { granted: s.granted.clone(), records, next_page })
    }
    async fn changes(&self, token: &str) -> Result<Changes, HealthError> {
        let mut s = self.state();
        if s.expired {
            return Ok(Changes::Expired);
        }
        s.change_pages += 1;
        let start: usize = token.parse().unwrap();
        let (mut upserted, mut deleted) = (vec![], vec![]);
        for change in s.log.iter().skip(start).take(2) {
            match change.clone() {
                Change::Put(r) => upserted.push(visible(r, &s.granted)),
                Change::Delete(id) => deleted.push(id),
            }
        }
        let next = (start + 2).min(s.log.len());
        let (granted, has_more) = (s.granted.clone(), next < s.log.len());
        Ok(Changes::Page { granted, upserted, deleted, next_token: next.to_string(), has_more })
    }
    async fn steps(&self, days: u32) -> Result<StepDays, HealthError> {
        assert_eq!(days, 30);
        if self.state().hold_steps {
            self.waiting.notify_one();
            self.go.notified().await;
        }
        let s = self.state();
        let period = ("2026-12-17".into(), "2027-01-15".into());
        Ok(StepDays {
            granted: s.granted.clone(),
            from_date: period.0,
            to_date: period.1,
            days: s.steps.clone(),
        })
    }
}

/// An invented 30-minute run that began the given number of hours ago.
pub fn run(id: &str, hours_ago: i64) -> ExternalExercise {
    let start_ms = NOW - hours_ago * HOUR;
    ExternalExercise {
        external_id: id.into(),
        source_package: "test.watch".into(),
        source_name: None,
        source_device: None,
        source_device_kind: None,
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

/// Connects and imports as if the person tapped the button.
pub async fn import(store: &Storage, fake: &Fake) -> Result<SyncResult, CoreError> {
    import_at(store, fake, NOW).await
}

pub async fn import_at(store: &Storage, fake: &Fake, now: i64) -> Result<SyncResult, CoreError> {
    connect(store, &[fitness_contracts::HealthDataType::Exercise]).await?;
    sync(store, fake, now, false).await.map(Option::unwrap)
}

pub async fn list(store: &Storage) -> Vec<ActivityDto> {
    let request =
        ListActivitiesRequest { from_date: "2020-01-01".into(), to_date: "2030-01-01".into(), cursor: None };
    store.list_activities(&request).await.unwrap().items
}

pub fn counted(items: &[ActivityDto]) -> usize {
    items.iter().filter(|a| a.superseded_by.is_none()).count()
}
