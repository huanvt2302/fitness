//! Imports exercise records from Health Connect. Repeating an import changes nothing.

use std::collections::HashSet;

use async_trait::async_trait;
use fitness_contracts::SyncResult;
use fitness_domain::{
    Activity, DataSource, NewActivity,
    health::{ExternalExercise, SessionSpan, is_same_activity, replaces},
};
use sqlx::SqliteConnection;
use thiserror::Error;
use uuid::Uuid;

use crate::{
    CoreError, Storage,
    storage::{insert_activity, spans_overlapping, update_imported_activity},
};

/// Reading older data needs a permission the app does not request.
const HISTORY_MS: i64 = 30 * 24 * 60 * 60 * 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum HealthError {
    #[error("health permission is missing")]
    PermissionDenied,
    #[error("Health Connect is not available")]
    Unavailable,
    #[error("Health Connect failed")]
    Failed,
}

#[derive(Debug, Clone, Default)]
pub struct RangePage {
    pub records: Vec<ExternalExercise>,
    pub next_page: Option<String>,
}

#[derive(Debug, Clone)]
pub enum Changes {
    Page {
        upserted: Vec<ExternalExercise>,
        deleted: Vec<String>,
        next_token: String,
        has_more: bool,
    },
    /// The marker is too old. Everything must be read again.
    Expired,
}

#[async_trait]
pub trait HealthSource: Send + Sync {
    async fn new_token(&self) -> Result<String, HealthError>;
    async fn range(&self, from_ms: i64, to_ms: i64, page: Option<String>) -> Result<RangePage, HealthError>;
    async fn changes(&self, token: &str) -> Result<Changes, HealthError>;
}

pub async fn last_sync_ms(storage: &Storage) -> Result<Option<i64>, CoreError> {
    Ok(sqlx::query_scalar("SELECT last_success_ms FROM health_sync_state WHERE record_type = 'EXERCISE'")
        .fetch_optional(storage.reader())
        .await?
        .flatten())
}

pub async fn sync(
    storage: &Storage,
    source: &dyn HealthSource,
    now_ms: i64,
) -> Result<SyncResult, CoreError> {
    let state: Option<(Option<String>, Option<i64>)> = sqlx::query_as(
        "SELECT changes_token, last_success_ms FROM health_sync_state WHERE record_type = 'EXERCISE'",
    )
    .fetch_optional(storage.reader())
    .await?;
    let (token, last_success) = state.unwrap_or_default();
    let mut result = SyncResult::default();
    if let Some(mut token) = token {
        loop {
            let Changes::Page { upserted, deleted, next_token, has_more } = source.changes(&token).await?
            else {
                let from = last_success.unwrap_or(0).max(now_ms - HISTORY_MS);
                return read_all(storage, source, from, now_ms).await;
            };
            let mut tx = storage.writer().begin().await?;
            for record in &upserted {
                upsert(&mut tx, record, now_ms, &mut result).await?;
            }
            for external_id in &deleted {
                remove(&mut tx, external_id, &mut result).await?;
            }
            save_token(&mut tx, &next_token, now_ms).await?;
            tx.commit().await?;
            if !has_more {
                return Ok(result);
            }
            token = next_token;
        }
    }
    read_all(storage, source, now_ms - HISTORY_MS, now_ms).await
}

/// Reads a whole period. Imported records missing from it were deleted at the source.
async fn read_all(
    storage: &Storage,
    source: &dyn HealthSource,
    from_ms: i64,
    now_ms: i64,
) -> Result<SyncResult, CoreError> {
    let mut result = SyncResult::default();
    // Taken first, so a change made during reading is seen next time.
    let token = source.new_token().await?;
    let mut records = Vec::new();
    let mut page = None;
    loop {
        let next = source.range(from_ms, now_ms, page).await?;
        records.extend(next.records);
        page = next.next_page;
        if page.is_none() {
            break;
        }
    }
    let seen: HashSet<&str> = records.iter().map(|r| r.external_id.as_str()).collect();
    let mut tx = storage.writer().begin().await?;
    let known: Vec<String> = sqlx::query_scalar(
        "SELECT external_id FROM imported_health_records
         WHERE record_type = 'EXERCISE' AND start_ms >= ?1 AND start_ms <= ?2",
    )
    .bind(from_ms)
    .bind(now_ms)
    .fetch_all(&mut *tx)
    .await?;
    for external_id in known.iter().filter(|id| !seen.contains(id.as_str())) {
        remove(&mut tx, external_id, &mut result).await?;
    }
    for record in &records {
        upsert(&mut tx, record, now_ms, &mut result).await?;
    }
    save_token(&mut tx, &token, now_ms).await?;
    tx.commit().await?;
    Ok(result)
}

async fn upsert(
    connection: &mut SqliteConnection,
    record: &ExternalExercise,
    now_ms: i64,
    result: &mut SyncResult,
) -> Result<(), CoreError> {
    let known: Option<(String, i64)> = sqlx::query_as(
        "SELECT session_id, external_modified_ms FROM imported_health_records WHERE external_id = ?1",
    )
    .bind(&record.external_id)
    .fetch_optional(&mut *connection)
    .await?;
    if known.as_ref().is_some_and(|(_, modified)| *modified >= record.modified_ms) {
        result.unchanged += 1;
        return Ok(());
    }
    let id = match &known {
        Some((id, _)) => Uuid::parse_str(id).map_err(|_| CoreError::Corrupt("session id"))?,
        None => Uuid::now_v7(),
    };
    let Ok(activity) = Activity::new(
        id,
        NewActivity {
            activity_type: record.activity_type,
            source: DataSource::HealthConnect,
            title: record.title.clone(),
            started_at_ms: record.start_ms,
            ended_at_ms: record.end_ms,
            utc_offset_minutes: record.utc_offset_minutes,
            active_ms: record.end_ms.saturating_sub(record.start_ms),
            distance_m: record.distance_m,
            avg_heart_rate_bpm: record.avg_heart_rate_bpm,
            notes: None,
        },
    ) else {
        // Another app's invalid record must not stop the rest.
        result.skipped += 1;
        return Ok(());
    };
    if known.is_some() {
        update_imported_activity(connection, &activity, now_ms).await?;
        result.updated += 1;
    } else {
        insert_activity(connection, &activity, now_ms).await?;
        result.added += 1;
    }
    sqlx::query(
        "INSERT INTO imported_health_records (external_id, record_type, source_package, source_device,
           session_id, start_ms, end_ms, payload_json, external_modified_ms, imported_at_ms)
         VALUES (?1, 'EXERCISE', ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
         ON CONFLICT (external_id) DO UPDATE SET source_package = excluded.source_package,
           source_device = excluded.source_device, start_ms = excluded.start_ms, end_ms = excluded.end_ms,
           payload_json = excluded.payload_json, external_modified_ms = excluded.external_modified_ms,
           imported_at_ms = excluded.imported_at_ms",
    )
    .bind(&record.external_id)
    .bind(&record.source_package)
    .bind(&record.source_device)
    .bind(id.to_string())
    .bind(record.start_ms)
    .bind(record.end_ms)
    .bind(serde_json::to_string(record).map_err(|_| CoreError::Corrupt("health record"))?)
    .bind(record.modified_ms)
    .bind(now_ms)
    .execute(&mut *connection)
    .await?;
    resolve_overlap(connection, &activity).await
}

pub(crate) async fn resolve_overlap(
    connection: &mut SqliteConnection,
    activity: &Activity,
) -> Result<(), CoreError> {
    let id = activity.id.to_string();
    let reviewed: bool = sqlx::query_scalar("SELECT overlap_reviewed FROM activity_sessions WHERE id = ?1")
        .bind(&id)
        .fetch_one(&mut *connection)
        .await?;
    if reviewed {
        return Ok(());
    }
    // A changed time can end an earlier overlap, so both directions start again.
    sqlx::query("UPDATE activity_sessions SET superseded_by = NULL WHERE id = ?1 OR superseded_by = ?1")
        .bind(&id)
        .execute(&mut *connection)
        .await?;
    let data = &activity.data;
    let span = SessionSpan {
        activity_type: data.activity_type,
        source: data.source,
        start_ms: data.started_at_ms,
        end_ms: data.ended_at_ms,
        metric_count: u8::from(data.distance_m.is_some()) + u8::from(data.avg_heart_rate_bpm.is_some()),
    };
    let same: Vec<_> = spans_overlapping(connection, activity.id, span.start_ms, span.end_ms)
        .await?
        .into_iter()
        .filter(|(_, other)| is_same_activity(&span, other))
        .collect();
    if let Some((winner, _)) = same.iter().find(|(_, other)| !replaces(&span, other)) {
        sqlx::query("UPDATE activity_sessions SET superseded_by = ?2 WHERE id = ?1")
            .bind(&id)
            .bind(winner.to_string())
            .execute(connection)
            .await?;
        return Ok(());
    }
    for (loser, _) in same {
        sqlx::query("UPDATE activity_sessions SET superseded_by = ?1 WHERE id = ?2 OR superseded_by = ?2")
            .bind(&id)
            .bind(loser.to_string())
            .execute(&mut *connection)
            .await?;
    }
    Ok(())
}

/// Removes the imported session, unless the user added notes to it.
async fn remove(
    connection: &mut SqliteConnection,
    external_id: &str,
    result: &mut SyncResult,
) -> Result<(), CoreError> {
    let session: Option<String> =
        sqlx::query_scalar("DELETE FROM imported_health_records WHERE external_id = ?1 RETURNING session_id")
            .bind(external_id)
            .fetch_optional(&mut *connection)
            .await?;
    if let Some(session) = session {
        sqlx::query("DELETE FROM activity_sessions WHERE id = ?1 AND notes IS NULL")
            .bind(session)
            .execute(connection)
            .await?;
        result.removed += 1;
    }
    Ok(())
}

async fn save_token(connection: &mut SqliteConnection, token: &str, now_ms: i64) -> Result<(), CoreError> {
    sqlx::query(
        "INSERT INTO health_sync_state (record_type, changes_token, token_issued_at_ms, last_success_ms)
         VALUES ('EXERCISE', ?1, ?2, ?2)
         ON CONFLICT (record_type) DO UPDATE SET changes_token = excluded.changes_token,
           token_issued_at_ms = excluded.token_issued_at_ms, last_success_ms = excluded.last_success_ms,
           last_error_code = NULL",
    )
    .bind(token)
    .bind(now_ms)
    .execute(connection)
    .await?;
    Ok(())
}
