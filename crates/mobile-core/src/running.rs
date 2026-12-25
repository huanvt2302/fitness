//! What is left to read of finished runs. Nothing here answers with a position.

use fitness_contracts::{Page, RouteShape, RouteState, RunDetail, RunRoute, RunSplit, RunSummary};
use fitness_domain::{
    ValidationError,
    fitness::{
        average_pace_s_per_km,
        route::{Drawing, RoutePoint, draw},
    },
};
use sqlx::SqliteConnection;
use uuid::Uuid;

use crate::{CoreError, Storage, storage::parse_id};

const PAGE_SIZE: i64 = 20;

#[derive(sqlx::FromRow)]
struct Row {
    id: String,
    title: Option<String>,
    started_at_ms: i64,
    ended_at_ms: i64,
    utc_offset_minutes: i32,
    active_ms: i64,
    no_signal_ms: i64,
    distance_m: Option<f64>,
    counted: bool,
}

/// The average leaves out the time without a signal.
fn pace(active_ms: i64, no_signal_ms: i64, distance_m: Option<f64>) -> Option<u32> {
    average_pace_s_per_km(active_ms.saturating_sub(no_signal_ms).max(0).unsigned_abs(), distance_m?)
}

/// Newest first. The cursor is the start time and ID of the last item.
pub async fn list(storage: &Storage, cursor: Option<&str>) -> Result<Page<RunSummary>, CoreError> {
    let (before_ms, before_id) = match cursor {
        None => (i64::MAX, String::new()),
        Some(cursor) => cursor
            .split_once('_')
            .and_then(|(ms, id)| Some((ms.parse().ok()?, Uuid::parse_str(id).ok()?.to_string())))
            .ok_or(ValidationError { field: "cursor", reason: "invalid" })?,
    };
    let mut rows: Vec<Row> = sqlx::query_as(
        "SELECT a.id, a.title, a.started_at_ms, a.ended_at_ms, a.utc_offset_minutes, a.active_ms,
           r.no_signal_ms, a.distance_m, a.superseded_by IS NULL AS counted
         FROM activity_sessions a JOIN running_sessions r ON r.session_id = a.id
         WHERE a.source = 'GPS' AND a.status = 'COMPLETED' AND (a.started_at_ms, a.id) < (?1, ?2)
         ORDER BY a.started_at_ms DESC, a.id DESC LIMIT ?3",
    )
    .bind(before_ms)
    .bind(before_id)
    .bind(PAGE_SIZE + 1)
    .fetch_all(storage.reader())
    .await?;
    let more = rows.len() as i64 > PAGE_SIZE;
    rows.truncate(PAGE_SIZE as usize);
    let next_cursor = rows.last().filter(|_| more).map(|last| format!("{}_{}", last.started_at_ms, last.id));
    let items = rows.into_iter().map(|row| {
        Ok(RunSummary {
            session_id: parse_id(&row.id)?,
            pace_s_per_km: pace(row.active_ms, row.no_signal_ms, row.distance_m),
            title: row.title,
            started_at_ms: row.started_at_ms,
            ended_at_ms: row.ended_at_ms,
            utc_offset_minutes: row.utc_offset_minutes,
            active_ms: row.active_ms,
            distance_m: row.distance_m,
            counted: row.counted,
        })
    });
    Ok(Page { items: items.collect::<Result<_, CoreError>>()?, next_cursor })
}

struct Finished {
    gap_ms: i64,
    no_signal_ms: i64,
    route_deleted: bool,
}

async fn finished(connection: &mut SqliteConnection, id: Uuid) -> Result<Finished, CoreError> {
    let row: Option<(i64, i64, bool)> = sqlx::query_as(
        "SELECT r.gap_ms, r.no_signal_ms, r.route_deleted_at_ms IS NOT NULL
         FROM running_sessions r JOIN activity_sessions a ON a.id = r.session_id
         WHERE a.id = ?1 AND a.source = 'GPS' AND a.status = 'COMPLETED'",
    )
    .bind(id.to_string())
    .fetch_optional(connection)
    .await?;
    let (gap_ms, no_signal_ms, route_deleted) = row.ok_or(CoreError::NotFound)?;
    Ok(Finished { gap_ms, no_signal_ms, route_deleted })
}

async fn detail(connection: &mut SqliteConnection, id: Uuid) -> Result<RunDetail, CoreError> {
    let run = finished(connection, id).await?;
    let splits: Vec<(u32, f64, i64, Option<u32>, bool)> = sqlx::query_as(
        "SELECT position, distance_m, active_ms, pace_s_per_km, has_gap FROM run_splits
         WHERE session_id = ?1 ORDER BY position",
    )
    .bind(id.to_string())
    .fetch_all(connection)
    .await?;
    let splits = splits.into_iter().map(|(position, distance_m, active_ms, pace_s_per_km, has_gap)| {
        RunSplit { position, distance_m, active_ms, pace_s_per_km, has_gap }
    });
    Ok(RunDetail {
        gap_ms: run.gap_ms,
        no_signal_ms: run.no_signal_ms,
        splits: splits.collect(),
        route_deleted: run.route_deleted,
    })
}

pub async fn get(storage: &Storage, id: Uuid) -> Result<RunDetail, CoreError> {
    detail(&mut *storage.reader().acquire().await?, id).await
}

/// A drawing without any coordinates of the earth.
pub async fn route(storage: &Storage, id: Uuid, whole: bool) -> Result<RunRoute, CoreError> {
    let mut connection = storage.reader().acquire().await?;
    if finished(&mut connection, id).await?.route_deleted {
        return Ok(RunRoute { state: RouteState::Deleted, shape: None });
    }
    let points: Vec<(u32, f64, f64)> = sqlx::query_as(
        "SELECT segment, latitude, longitude FROM route_points WHERE session_id = ?1 ORDER BY seq",
    )
    .bind(id.to_string())
    .fetch_all(&mut *connection)
    .await?;
    let points: Vec<RoutePoint> = points
        .into_iter()
        .map(|(segment, latitude, longitude)| RoutePoint { segment, latitude, longitude })
        .collect();
    Ok(match draw(&points, whole) {
        Drawing::EndsOnly => RunRoute { state: RouteState::EndsOnly, shape: None },
        Drawing::TooShort => RunRoute { state: RouteState::TooShort, shape: None },
        Drawing::Shape(shape) => {
            let [start, end] = shape.ends.map_or([None, None], |ends| ends.map(Some));
            RunRoute {
                state: RouteState::Available,
                shape: Some(RouteShape { lines: shape.lines, start, end }),
            }
        }
    })
}

/// Time, distance and kilometres stay. Repeating it changes nothing.
pub async fn delete_route(storage: &Storage, id: Uuid, now_ms: i64) -> Result<RunDetail, CoreError> {
    let mut tx = storage.writer().begin().await?;
    if !finished(&mut tx, id).await?.route_deleted {
        sqlx::query("DELETE FROM route_points WHERE session_id = ?1")
            .bind(id.to_string())
            .execute(&mut *tx)
            .await?;
        sqlx::query("UPDATE running_sessions SET route_deleted_at_ms = ?2 WHERE session_id = ?1")
            .bind(id.to_string())
            .bind(now_ms)
            .execute(&mut *tx)
            .await?;
    }
    let detail = detail(&mut tx, id).await?;
    tx.commit().await?;
    // The deleted positions must not stay in the journal either.
    storage.empty_journal().await;
    Ok(detail)
}
