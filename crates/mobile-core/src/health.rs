//! Imports workouts and daily steps from Health Connect. Repeating an import changes nothing.

use std::collections::{BTreeSet, HashSet};

use async_trait::async_trait;
use fitness_contracts::{
    DailySteps, DeviceKind, HealthAvailability, HealthDataType, HealthLink, HealthSourceApp, HealthStatus,
    HealthStepsRequest, SyncResult,
};
use fitness_domain::{
    Activity, DataSource, NewActivity,
    health::{ExternalExercise, HealthType},
};
use jiff::ToSpan;
use sqlx::{FromRow, Sqlite, SqliteConnection, Transaction};
use thiserror::Error;
use uuid::Uuid;

use crate::{
    CoreError, Storage,
    overlap::{delete_session, resolve},
    storage::{find_activity, insert_activity, parse_id, update_imported_activity},
    text::{date, invalid},
};

const DAY_MS: i64 = 24 * 60 * 60 * 1000;
/// Reading older data needs a permission the app does not request.
const HISTORY_DAYS: u32 = 30;
/// Watches add distance and heart rate later, and that does not change the session.
const RECENT_DAYS: i64 = 7;
const AUTOMATIC_GAP_MS: i64 = 15 * 60 * 1000;
const MAX_STEP_DAYS: i64 = 366;
const MAX_SOURCES: i64 = 10;
/// The source of a session whose origin was not kept.
pub(crate) const UNKNOWN_APP: &str = "Health Connect";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum HealthError {
    #[error("health permission is missing")]
    PermissionDenied,
    #[error("Health Connect is not available")]
    Unavailable,
    #[error("no app can open the store")]
    NoStore,
    #[error("Health Connect failed")]
    Failed,
}

pub type Granted = BTreeSet<HealthType>;

/// `granted`: what was allowed for this reading. A value of another type is unknown, not missing.
#[derive(Debug, Clone, Default)]
pub struct RangePage {
    pub granted: Granted,
    pub records: Vec<ExternalExercise>,
    pub next_page: Option<String>,
}

#[derive(Debug, Clone)]
pub enum Changes {
    Page {
        granted: Granted,
        upserted: Vec<ExternalExercise>,
        deleted: Vec<String>,
        next_token: String,
        has_more: bool,
    },
    /// The marker is too old. Everything must be read again.
    Expired,
}

/// The totals of Health Connect. A day without a value is left out.
#[derive(Debug, Clone, Default)]
pub struct StepDays {
    pub granted: Granted,
    pub from_date: String,
    pub to_date: String,
    pub days: Vec<(String, u32)>,
}

#[async_trait]
pub trait HealthSource: Send + Sync {
    async fn granted(&self) -> Result<Granted, HealthError>;
    async fn new_token(&self) -> Result<String, HealthError>;
    async fn range(&self, from_ms: i64, to_ms: i64, page: Option<String>) -> Result<RangePage, HealthError>;
    async fn changes(&self, token: &str) -> Result<Changes, HealthError>;
    async fn steps(&self, days: u32) -> Result<StepDays, HealthError>;
}

// Connection

#[derive(FromRow)]
struct Connection {
    connected: bool,
    read_types: String,
    changes_token: Option<String>,
    last_attempt_ms: Option<i64>,
    last_success_ms: Option<i64>,
    last_failed: bool,
}

async fn connection(storage: &Storage) -> Result<Connection, CoreError> {
    let row = sqlx::query_as(
        "SELECT connected, read_types, changes_token, last_attempt_ms, last_success_ms, last_failed
         FROM health_connection WHERE id = 1",
    );
    Ok(row.fetch_one(storage.reader()).await?)
}

pub(crate) fn device_kind(name: &str) -> Option<DeviceKind> {
    match name {
        "WATCH" => Some(DeviceKind::Watch),
        "PHONE" => Some(DeviceKind::Phone),
        "OTHER" => Some(DeviceKind::Other),
        _ => None,
    }
}

/// Name, device, kind of device, number of sessions and start of the newest one.
type SourceRow = (String, Option<String>, Option<String>, u32, i64);

pub async fn status(
    storage: &Storage,
    availability: HealthAvailability,
    granted: Vec<HealthDataType>,
) -> Result<HealthStatus, CoreError> {
    let connection = connection(storage).await?;
    let can_read = granted.iter().any(|t| matches!(t, HealthDataType::Exercise | HealthDataType::Steps));
    let link = match (connection.connected, can_read) {
        (false, _) => HealthLink::NotConnected,
        (true, false) => HealthLink::NeedsPermission,
        (true, true) => HealthLink::Connected,
    };
    let (imported_sessions, imported_step_days) = sqlx::query_as(
        "SELECT (SELECT COUNT(*) FROM activity_sessions WHERE source = 'HEALTH_CONNECT'),
                (SELECT COUNT(*) FROM daily_steps)",
    )
    .fetch_one(storage.reader())
    .await?;
    // SQLite takes the other columns from the row with the maximum.
    let sources: Vec<SourceRow> = sqlx::query_as(
        "SELECT COALESCE(source_name, source_package), source_device, source_device_kind, COUNT(*), MAX(start_ms)
         FROM imported_health_records WHERE session_id IS NOT NULL
         GROUP BY source_package ORDER BY MAX(start_ms) DESC, source_package LIMIT ?1",
    )
    .bind(MAX_SOURCES)
    .fetch_all(storage.reader())
    .await?;
    let sources = sources.into_iter().map(|(name, device, kind, sessions, last_started_at_ms)| {
        let device_kind = kind.as_deref().and_then(device_kind);
        HealthSourceApp { name, device, device_kind, sessions, last_started_at_ms }
    });
    Ok(HealthStatus {
        availability,
        link,
        granted,
        last_sync_ms: connection.last_success_ms,
        last_sync_failed: connection.last_failed,
        imported_sessions,
        imported_step_days,
        sources: sources.collect(),
    })
}

/// After Android's question: connects if something can be read. Otherwise the connection stays as it was.
pub async fn connect(storage: &Storage, granted: &[HealthDataType]) -> Result<(), CoreError> {
    if granted.iter().any(|t| matches!(t, HealthDataType::Exercise | HealthDataType::Steps)) {
        sqlx::query("UPDATE health_connection SET connected = 1").execute(storage.writer()).await?;
    }
    Ok(())
}

pub async fn disconnect(storage: &Storage, delete_imported: bool) -> Result<(), CoreError> {
    let mut tx = storage.writer().begin().await?;
    sqlx::query(
        "UPDATE health_connection SET connected = 0, changes_token = NULL, read_types = '', last_failed = 0",
    )
    .execute(&mut *tx)
    .await?;
    if delete_imported {
        // Own sessions that were linked to an imported one count again.
        for sql in [
            "DELETE FROM activity_sessions WHERE source = 'HEALTH_CONNECT'",
            "DELETE FROM imported_health_records",
            "DELETE FROM daily_steps",
            "UPDATE health_connection SET last_success_ms = NULL, last_attempt_ms = NULL",
        ] {
            sqlx::query(sql).execute(&mut *tx).await?;
        }
    }
    tx.commit().await?;
    if delete_imported {
        storage.empty_journal().await;
    }
    Ok(())
}

pub async fn steps(storage: &Storage, request: HealthStepsRequest) -> Result<Vec<DailySteps>, CoreError> {
    let (from, to) = (date(&request.from_date, "fromDate")?, date(&request.to_date, "toDate")?);
    if to >= from.saturating_add(MAX_STEP_DAYS.days()) {
        return invalid("toDate", "tooLong");
    }
    let rows: Vec<(String, u32)> = sqlx::query_as(
        "SELECT local_date, steps FROM daily_steps WHERE local_date BETWEEN ?1 AND ?2 ORDER BY local_date DESC",
    )
    .bind(from.to_string())
    .bind(to.to_string())
    .fetch_all(storage.reader())
    .await?;
    Ok(rows.into_iter().map(|(local_date, steps)| DailySteps { local_date, steps }).collect())
}

// Import

/// `None`: nothing was imported, because it is not time yet or the person has disconnected.
pub async fn sync(
    storage: &Storage,
    source: &dyn HealthSource,
    now_ms: i64,
    automatic: bool,
) -> Result<Option<SyncResult>, CoreError> {
    let refuse =
        |reason| if automatic { Ok(None) } else { Err(CoreError::ConflictIn("healthConnect", reason)) };
    let Ok(_one_at_a_time) = storage.importing().try_lock() else {
        return refuse("running");
    };
    let state = connection(storage).await?;
    if !state.connected {
        return refuse("notConnected");
    }
    let is_recent = |last: i64| (0..AUTOMATIC_GAP_MS).contains(&(now_ms - last));
    if automatic && state.last_attempt_ms.is_some_and(is_recent) {
        return Ok(None);
    }
    sqlx::query("UPDATE health_connection SET last_attempt_ms = ?1")
        .bind(now_ms)
        .execute(storage.writer())
        .await?;
    let mut import = Import { storage, source, now_ms, result: SyncResult::default() };
    match import.run(state).await {
        Ok(Some(())) => Ok(Some(import.result)),
        Ok(None) => Ok(None),
        Err(error) => {
            sqlx::query("UPDATE health_connection SET last_failed = 1 WHERE connected = 1")
                .execute(storage.writer())
                .await?;
            Err(error)
        }
    }
}

struct Import<'a> {
    storage: &'a Storage,
    source: &'a dyn HealthSource,
    now_ms: i64,
    result: SyncResult,
}

/// `None` when the person disconnected in the meantime. Then nothing more is written.
type Step<T> = Result<Option<T>, CoreError>;

/// Continues with the value, or stops the import.
macro_rules! go_on {
    ($step:expr) => {
        match $step {
            Some(value) => value,
            None => return Ok(None),
        }
    };
}

impl Import<'_> {
    async fn begin(&self) -> Step<Transaction<'static, Sqlite>> {
        let mut tx = self.storage.writer().begin().await?;
        let connected: bool =
            sqlx::query_scalar("SELECT connected FROM health_connection").fetch_one(&mut *tx).await?;
        Ok(connected.then_some(tx))
    }

    async fn run(&mut self, state: Connection) -> Step<()> {
        let granted = self.source.granted().await?;
        if granted.contains(&HealthType::Exercise) {
            go_on!(self.sessions(&state, granted.clone()).await?);
        } else {
            let mut tx = go_on!(self.begin().await?);
            sqlx::query("UPDATE health_connection SET changes_token = NULL, read_types = ''")
                .execute(&mut *tx)
                .await?;
            tx.commit().await?;
            if !granted.contains(&HealthType::Steps) {
                return Err(HealthError::PermissionDenied.into());
            }
        }
        if granted.contains(&HealthType::Steps) {
            go_on!(self.steps().await?);
        }
        let mut tx = go_on!(self.begin().await?);
        sqlx::query("UPDATE health_connection SET last_success_ms = ?1, last_failed = 0")
            .bind(self.now_ms)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(Some(()))
    }

    async fn sessions(&mut self, state: &Connection, mut granted: Granted) -> Step<()> {
        granted.remove(&HealthType::Steps);
        let known: HashSet<&str> = state.read_types.split(',').collect();
        let has_all = granted.iter().all(|kind| known.contains(kind.as_str()));
        let mut token = state.changes_token.clone().filter(|_| has_all);
        while let Some(marker) = token {
            let page = self.source.changes(&marker).await?;
            let Changes::Page { granted: allowed, upserted, deleted, next_token, has_more } = page else {
                return self.read_everything(granted).await;
            };
            granted.retain(|kind| allowed.contains(kind));
            let mut tx = go_on!(self.begin().await?);
            for record in &upserted {
                self.upsert(&mut tx, record, &allowed).await?;
            }
            for external_id in &deleted {
                self.remove(&mut tx, external_id).await?;
            }
            save_token(&mut tx, &next_token).await?;
            tx.commit().await?;
            if !has_more {
                let from = self.now_ms - RECENT_DAYS * DAY_MS;
                let records = self.read(from, &mut granted).await?;
                let mut tx = go_on!(self.begin().await?);
                for (record, allowed) in &records {
                    self.upsert(&mut tx, record, allowed).await?;
                }
                save_types(&mut tx, &granted).await?;
                tx.commit().await?;
                return Ok(Some(()));
            }
            token = Some(next_token);
        }
        self.read_everything(granted).await
    }

    /// Sessions that began since then, each with what was allowed when it was read.
    async fn read(
        &self,
        from_ms: i64,
        granted: &mut Granted,
    ) -> Result<Vec<(ExternalExercise, Granted)>, CoreError> {
        let mut records = Vec::new();
        let mut page = None;
        loop {
            let next = self.source.range(from_ms, self.now_ms, page).await?;
            granted.retain(|kind| next.granted.contains(kind));
            records.extend(next.records.into_iter().map(|record| (record, next.granted.clone())));
            page = next.next_page;
            if page.is_none() {
                return Ok(records);
            }
        }
    }

    /// Reads the whole period. Known sessions that are missing in it were deleted at the source.
    async fn read_everything(&mut self, mut granted: Granted) -> Step<()> {
        // Taken first, so a change made during reading is seen next time.
        let token = self.source.new_token().await?;
        let from_ms = self.now_ms - i64::from(HISTORY_DAYS) * DAY_MS;
        let records = self.read(from_ms, &mut granted).await?;
        let mut tx = go_on!(self.begin().await?);
        // An emptied or new Health Connect looks the same as one where everything was deleted.
        if !records.is_empty() {
            let seen: HashSet<&str> = records.iter().map(|(r, _)| r.external_id.as_str()).collect();
            // The edge of the period is not exact, because it is counted in the time of the source.
            let known: Vec<String> = sqlx::query_scalar(
                "SELECT external_id FROM imported_health_records
                 WHERE session_id IS NOT NULL AND restored = 0 AND start_ms > ?1 AND start_ms < ?2",
            )
            .bind(from_ms + DAY_MS)
            .bind(self.now_ms)
            .fetch_all(&mut *tx)
            .await?;
            for external_id in known.iter().filter(|id| !seen.contains(id.as_str())) {
                self.remove(&mut tx, external_id).await?;
            }
        }
        for (record, allowed) in &records {
            self.upsert(&mut tx, record, allowed).await?;
        }
        save_token(&mut tx, &token).await?;
        save_types(&mut tx, &granted).await?;
        tx.commit().await?;
        Ok(Some(()))
    }

    async fn upsert(
        &mut self,
        connection: &mut SqliteConnection,
        record: &ExternalExercise,
        allowed: &Granted,
    ) -> Result<(), CoreError> {
        // Health Connect knows it now, so from here on its absence means that it was deleted.
        sqlx::query(
            "UPDATE imported_health_records SET restored = 0 WHERE external_id = ?1 AND restored = 1",
        )
        .bind(&record.external_id)
        .execute(&mut *connection)
        .await?;
        let known: Option<(Option<String>, i64)> = sqlx::query_as(
            "SELECT session_id, external_modified_ms FROM imported_health_records WHERE external_id = ?1",
        )
        .bind(&record.external_id)
        .fetch_optional(&mut *connection)
        .await?;
        let old = match known {
            // The person deleted it here, or this version is older.
            Some((None, _)) => {
                self.result.unchanged += 1;
                return Ok(());
            }
            Some((_, modified)) if modified > record.modified_ms => {
                self.result.unchanged += 1;
                return Ok(());
            }
            Some((Some(session), _)) => Some(find_activity(connection, parse_id(&session)?).await?),
            None => None,
        };
        // Taking a permission away must not erase what was already imported.
        let keep = |kind| !allowed.contains(&kind);
        let distance = old.as_ref().filter(|_| keep(HealthType::Distance)).map(|old| old.distance_m);
        let rate = old.as_ref().filter(|_| keep(HealthType::HeartRate)).map(|old| old.avg_heart_rate_bpm);
        let data = NewActivity {
            activity_type: record.activity_type,
            source: DataSource::HealthConnect,
            title: record.title.clone(),
            started_at_ms: record.start_ms,
            ended_at_ms: record.end_ms,
            utc_offset_minutes: record.utc_offset_minutes,
            active_ms: record.end_ms.saturating_sub(record.start_ms),
            distance_m: distance.unwrap_or(record.distance_m),
            avg_heart_rate_bpm: rate.unwrap_or(record.avg_heart_rate_bpm),
            notes: None,
        };
        let id = old.as_ref().map_or_else(Uuid::now_v7, |old| old.id);
        let activity = Activity::new(id, data);
        let Some(activity) = activity.ok().filter(|_| record.end_ms <= self.now_ms + DAY_MS) else {
            // Another app's invalid record must not stop the rest.
            self.result.skipped += 1;
            return Ok(());
        };
        let data = &activity.data;
        let is_same = old.as_ref().is_some_and(|old| {
            old.activity_type == data.activity_type.into()
                && old.title == data.title
                && (old.started_at_ms, old.ended_at_ms, old.utc_offset_minutes, old.active_ms)
                    == (data.started_at_ms, data.ended_at_ms, data.utc_offset_minutes, data.active_ms)
                && (old.distance_m, old.avg_heart_rate_bpm) == (data.distance_m, data.avg_heart_rate_bpm)
        });
        if old.is_none() {
            insert_activity(connection, &activity, self.now_ms).await?;
            self.result.added += 1;
        } else if !is_same {
            update_imported_activity(connection, &activity, self.now_ms).await?;
            self.result.updated += 1;
        } else {
            self.result.unchanged += 1;
        }
        sqlx::query(
            "INSERT INTO imported_health_records (external_id, record_type, source_package, source_name,
               source_device, source_device_kind, session_id, start_ms, end_ms, external_modified_ms,
               imported_at_ms)
             VALUES (?1, 'EXERCISE', ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
             ON CONFLICT (external_id) DO UPDATE SET source_package = excluded.source_package,
               source_name = COALESCE(excluded.source_name, source_name),
               source_device = excluded.source_device, source_device_kind = excluded.source_device_kind,
               start_ms = excluded.start_ms, end_ms = excluded.end_ms,
               external_modified_ms = excluded.external_modified_ms, removed_at_source_ms = NULL",
        )
        .bind(&record.external_id)
        .bind(&record.source_package)
        .bind(&record.source_name)
        .bind(&record.source_device)
        .bind(record.source_device_kind.as_deref().filter(|kind| device_kind(kind).is_some()))
        .bind(id.to_string())
        .bind(record.start_ms)
        .bind(record.end_ms)
        .bind(record.modified_ms)
        .bind(self.now_ms)
        .execute(&mut *connection)
        .await?;
        if is_same { Ok(()) } else { resolve(connection, id).await }
    }

    /// Removes a session that its source deleted. With notes it stays, and only its origin says so.
    async fn remove(
        &mut self,
        connection: &mut SqliteConnection,
        external_id: &str,
    ) -> Result<(), CoreError> {
        let known: Option<(String, bool)> = sqlx::query_as(
            "SELECT a.id, a.notes IS NOT NULL FROM imported_health_records i
             JOIN activity_sessions a ON a.id = i.session_id
             WHERE i.external_id = ?1 AND i.removed_at_source_ms IS NULL",
        )
        .bind(external_id)
        .fetch_optional(&mut *connection)
        .await?;
        let Some((session, has_notes)) = known else {
            return Ok(());
        };
        if has_notes {
            sqlx::query(
                "UPDATE imported_health_records SET removed_at_source_ms = ?2 WHERE external_id = ?1",
            )
            .bind(external_id)
            .bind(self.now_ms)
            .execute(connection)
            .await?;
        } else {
            sqlx::query("DELETE FROM imported_health_records WHERE external_id = ?1")
                .bind(external_id)
                .execute(&mut *connection)
                .await?;
            delete_session(connection, parse_id(&session)?).await?;
            self.result.removed += 1;
        }
        Ok(())
    }

    async fn steps(&mut self) -> Step<()> {
        let answer = self.source.steps(HISTORY_DAYS).await?;
        if !answer.granted.contains(&HealthType::Steps) || answer.days.is_empty() {
            return Ok(Some(()));
        }
        let mut tx = go_on!(self.begin().await?);
        sqlx::query("DELETE FROM daily_steps WHERE local_date BETWEEN ?1 AND ?2")
            .bind(&answer.from_date)
            .bind(&answer.to_date)
            .execute(&mut *tx)
            .await?;
        for (day, steps) in &answer.days {
            sqlx::query(
                "INSERT OR REPLACE INTO daily_steps (local_date, steps, updated_at_ms) VALUES (?1, ?2, ?3)",
            )
            .bind(date(day, "localDate")?.to_string())
            .bind(steps)
            .bind(self.now_ms)
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(Some(()))
    }
}

async fn save_token(connection: &mut SqliteConnection, token: &str) -> Result<(), CoreError> {
    sqlx::query("UPDATE health_connection SET changes_token = ?1").bind(token).execute(connection).await?;
    Ok(())
}

async fn save_types(connection: &mut SqliteConnection, granted: &Granted) -> Result<(), CoreError> {
    let types: Vec<&str> = granted.iter().map(|kind| kind.as_str()).collect();
    sqlx::query("UPDATE health_connection SET read_types = ?1")
        .bind(types.join(","))
        .execute(connection)
        .await?;
    Ok(())
}
