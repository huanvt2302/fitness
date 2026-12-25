//! One workout can arrive from several apps. One of them is counted, and the others link to it.
//! A link always points to a counted session. What the person decided is never changed by an import.

use fitness_contracts::{
    ActivityOrigin, ImportedFrom, OverlapChoice, OverlapItem, OverlapRequest, SourceKind,
};
use fitness_domain::{
    ActivityType, DataSource,
    health::{SessionSpan, is_same_activity, replaces},
};
use sqlx::{FromRow, SqliteConnection};
use uuid::Uuid;

use crate::{
    CoreError, Storage,
    health::device_kind,
    storage::{find_activity, parse_id},
    text::invalid,
};

struct Session {
    id: Uuid,
    span: SessionSpan,
    reviewed: bool,
    superseded_by: Option<Uuid>,
}

#[derive(FromRow)]
struct Row {
    id: String,
    activity_type: String,
    source: String,
    started_at_ms: i64,
    ended_at_ms: i64,
    metric_count: u8,
    overlap_reviewed: bool,
    superseded_by: Option<String>,
}

const COLUMNS: &str =
    "id, activity_type, source, started_at_ms, ended_at_ms, overlap_reviewed, superseded_by,
    (distance_m IS NOT NULL) + (avg_heart_rate_bpm IS NOT NULL) AS metric_count";

impl TryFrom<Row> for Session {
    type Error = CoreError;

    fn try_from(row: Row) -> Result<Self, CoreError> {
        Ok(Self {
            id: parse_id(&row.id)?,
            span: SessionSpan {
                activity_type: ActivityType::parse(&row.activity_type)
                    .ok_or(CoreError::Corrupt("activity type"))?,
                source: DataSource::parse(&row.source).ok_or(CoreError::Corrupt("source"))?,
                start_ms: row.started_at_ms,
                end_ms: row.ended_at_ms,
                metric_count: row.metric_count,
            },
            reviewed: row.overlap_reviewed,
            superseded_by: row.superseded_by.as_deref().map(parse_id).transpose()?,
        })
    }
}

async fn load(connection: &mut SqliteConnection, id: Uuid) -> Result<Session, CoreError> {
    let sql = format!("SELECT {COLUMNS} FROM activity_sessions WHERE id = ?1 AND status = 'COMPLETED'");
    let row: Option<Row> =
        sqlx::query_as(sqlx::AssertSqlSafe(sql)).bind(id.to_string()).fetch_optional(connection).await?;
    row.ok_or(CoreError::NotFound)?.try_into()
}

/// Counted sessions that are the same workout, the earliest first.
async fn counted_like(connection: &mut SqliteConnection, this: &Session) -> Result<Vec<Session>, CoreError> {
    let sql = format!(
        "SELECT {COLUMNS} FROM activity_sessions
         WHERE status = 'COMPLETED' AND superseded_by IS NULL
           AND id <> ?1 AND started_at_ms < ?3 AND ended_at_ms > ?2
         ORDER BY created_at_ms, id"
    );
    let rows: Vec<Row> = sqlx::query_as(sqlx::AssertSqlSafe(sql))
        .bind(this.id.to_string())
        .bind(this.span.start_ms)
        .bind(this.span.end_ms)
        .fetch_all(connection)
        .await?;
    let sessions = rows.into_iter().map(Session::try_from).collect::<Result<Vec<_>, _>>()?;
    Ok(sessions.into_iter().filter(|other| is_same_activity(&this.span, &other.span)).collect())
}

/// The sessions that link to this one, the earliest first.
pub(crate) async fn linked_to(connection: &mut SqliteConnection, id: Uuid) -> Result<Vec<Uuid>, CoreError> {
    let ids: Vec<String> = sqlx::query_scalar(
        "SELECT id FROM activity_sessions WHERE superseded_by = ?1 ORDER BY created_at_ms, id",
    )
    .bind(id.to_string())
    .fetch_all(connection)
    .await?;
    ids.iter().map(|id| parse_id(id)).collect()
}

/// Finds the counted one again after a session was added or changed.
pub(crate) async fn resolve(connection: &mut SqliteConnection, id: Uuid) -> Result<(), CoreError> {
    let ids: Vec<String> = sqlx::query_scalar(
        "SELECT id FROM activity_sessions WHERE id = ?1 OR superseded_by = ?1 ORDER BY created_at_ms, id",
    )
    .bind(id.to_string())
    .fetch_all(&mut *connection)
    .await?;
    let ids = ids.iter().map(|id| parse_id(id)).collect::<Result<Vec<_>, _>>()?;
    sqlx::query(
        "UPDATE activity_sessions SET superseded_by = NULL
         WHERE (id = ?1 OR superseded_by = ?1) AND overlap_reviewed = 0",
    )
    .bind(id.to_string())
    .execute(&mut *connection)
    .await?;
    settle(connection, &ids).await
}

/// Places sessions without a link, one after the other. Also for those whose counted session was deleted.
pub(crate) async fn settle(connection: &mut SqliteConnection, ids: &[Uuid]) -> Result<(), CoreError> {
    for (i, id) in ids.iter().enumerate() {
        let this = load(connection, *id).await?;
        // An earlier one of this group may have taken it already.
        if this.reviewed || this.superseded_by.is_some() {
            continue;
        }
        let is_imported = this.span.source == DataSource::HealthConnect;
        let mut matches = counted_like(connection, &this).await?;
        // A reviewed one keeps its state, so it can only win, and never against an own session.
        matches.retain(|other| if other.reviewed { is_imported } else { !ids[i + 1..].contains(&other.id) });
        let winner = matches
            .iter()
            .filter(|other| other.reviewed || !replaces(&this.span, &other.span))
            .reduce(|best, other| {
                let is_better = if best.reviewed == other.reviewed {
                    replaces(&other.span, &best.span)
                } else {
                    other.reviewed
                };
                if is_better { other } else { best }
            });
        if let Some(winner) = winner {
            link(connection, this.id, winner.id).await?;
        } else {
            for loser in &matches {
                link(connection, loser.id, this.id).await?;
            }
        }
    }
    Ok(())
}

/// Everything that was linked to the loser moves along.
async fn link(connection: &mut SqliteConnection, loser: Uuid, winner: Uuid) -> Result<(), CoreError> {
    sqlx::query("UPDATE activity_sessions SET superseded_by = ?2 WHERE id = ?1 OR superseded_by = ?1")
        .bind(loser.to_string())
        .bind(winner.to_string())
        .execute(connection)
        .await?;
    Ok(())
}

/// Deletes a session. Those that were hidden behind it are placed again.
pub(crate) async fn delete_session(connection: &mut SqliteConnection, id: Uuid) -> Result<(), CoreError> {
    let hidden = linked_to(connection, id).await?;
    sqlx::query("DELETE FROM activity_sessions WHERE id = ?1")
        .bind(id.to_string())
        .execute(&mut *connection)
        .await?;
    settle(connection, &hidden).await
}

/// The person decides whether two sessions are one workout. Imports leave both as they are from then on.
pub async fn choose(storage: &Storage, request: OverlapRequest) -> Result<ActivityOrigin, CoreError> {
    let mut tx = storage.writer().begin().await?;
    let this = load(&mut tx, request.activity_id).await?;
    let other = load(&mut tx, request.other_id).await?;
    match request.choice {
        OverlapChoice::Separate => {
            let hidden = [(&this, &other), (&other, &this)]
                .into_iter()
                .find(|(hidden, counted)| hidden.superseded_by == Some(counted.id));
            let Some((hidden, _)) = hidden else {
                return invalid("otherId", "notSame");
            };
            sqlx::query("UPDATE activity_sessions SET superseded_by = NULL WHERE id = ?1")
                .bind(hidden.id.to_string())
                .execute(&mut *tx)
                .await?;
        }
        OverlapChoice::Merge => {
            let both_count = this.superseded_by.is_none() && other.superseded_by.is_none();
            if this.id == other.id || !both_count || !is_same_activity(&this.span, &other.span) {
                return invalid("otherId", "notSame");
            }
            let is_first: bool = sqlx::query_scalar(
                "SELECT (a.created_at_ms, a.id) < (b.created_at_ms, b.id)
                 FROM activity_sessions a, activity_sessions b WHERE a.id = ?1 AND b.id = ?2",
            )
            .bind(this.id.to_string())
            .bind(other.id.to_string())
            .fetch_one(&mut *tx)
            .await?;
            let (first, second) = if is_first { (&this, &other) } else { (&other, &this) };
            if replaces(&second.span, &first.span) {
                link(&mut tx, first.id, second.id).await?;
            } else {
                link(&mut tx, second.id, first.id).await?;
            }
        }
    }
    sqlx::query("UPDATE activity_sessions SET overlap_reviewed = 1 WHERE id IN (?1, ?2)")
        .bind(this.id.to_string())
        .bind(other.id.to_string())
        .execute(&mut *tx)
        .await?;
    let origin = origin_of(&mut tx, this.id).await?;
    tx.commit().await?;
    Ok(origin)
}

pub async fn origin(storage: &Storage, id: Uuid) -> Result<ActivityOrigin, CoreError> {
    origin_of(&mut *storage.reader().acquire().await?, id).await
}

type ImportRow = (String, Option<String>, Option<String>, i64, bool);

async fn origin_of(connection: &mut SqliteConnection, id: Uuid) -> Result<ActivityOrigin, CoreError> {
    let activity = find_activity(connection, id).await?;
    let mut imported = None;
    if activity.source == SourceKind::HealthConnect {
        let row: Option<ImportRow> = sqlx::query_as(
            "SELECT COALESCE(source_name, source_package), source_device, source_device_kind, imported_at_ms,
               removed_at_source_ms IS NOT NULL
             FROM imported_health_records WHERE session_id = ?1",
        )
        .bind(id.to_string())
        .fetch_optional(&mut *connection)
        .await?;
        let row = match row {
            Some(row) => row,
            // The first version forgot the source when it deleted a session that has notes.
            None => {
                let created = sqlx::query_scalar("SELECT created_at_ms FROM activity_sessions WHERE id = ?1");
                let created = created.bind(id.to_string()).fetch_one(&mut *connection).await?;
                (crate::health::UNKNOWN_APP.to_owned(), None, None, created, true)
            }
        };
        let (app, device, kind, imported_at_ms, removed_at_source) = row;
        let device_kind = kind.as_deref().and_then(device_kind);
        imported = Some(ImportedFrom { app, device, device_kind, imported_at_ms, removed_at_source });
    }
    let this = load(connection, id).await?;
    let mut ids: Vec<(Uuid, bool)> =
        linked_to(connection, id).await?.into_iter().map(|id| (id, true)).collect();
    ids.extend(this.superseded_by.map(|id| (id, true)));
    for other in counted_like(connection, &this).await? {
        if Some(other.id) != this.superseded_by {
            ids.push((other.id, false));
        }
    }
    let mut same = Vec::with_capacity(ids.len());
    for (id, merged) in ids {
        let activity = find_activity(connection, id).await?;
        same.push(OverlapItem { counted: activity.superseded_by.is_none(), activity, merged });
    }
    same.sort_by_key(|item| (item.activity.started_at_ms, item.activity.id));
    Ok(ActivityOrigin { imported, same })
}
