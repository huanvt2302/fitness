use fitness_contracts::{ActivityDto, ListActivitiesRequest, Page};
use fitness_domain::{Activity, ActivityType, DataSource, NewActivity, ValidationError, health::SessionSpan};
use sqlx::{FromRow, SqliteConnection};
use uuid::Uuid;

use super::Storage;
use crate::CoreError;

const PAGE_SIZE: i64 = 50;

#[derive(FromRow)]
struct Row {
    id: String,
    activity_type: String,
    source: String,
    source_package: Option<String>,
    title: Option<String>,
    started_at_ms: i64,
    ended_at_ms: i64,
    utc_offset_minutes: i32,
    active_ms: i64,
    distance_m: Option<f64>,
    avg_heart_rate_bpm: Option<u16>,
    notes: Option<String>,
    superseded_by: Option<String>,
}

pub(crate) fn parse_id(text: &str) -> Result<Uuid, CoreError> {
    Uuid::parse_str(text).map_err(|_| CoreError::Corrupt("id"))
}

impl TryFrom<Row> for ActivityDto {
    type Error = CoreError;

    fn try_from(row: Row) -> Result<Self, CoreError> {
        Ok(Self {
            id: parse_id(&row.id)?,
            activity_type: ActivityType::parse(&row.activity_type)
                .ok_or(CoreError::Corrupt("activity type"))?
                .into(),
            source: DataSource::parse(&row.source).ok_or(CoreError::Corrupt("source"))?.into(),
            source_app: row.source_package,
            title: row.title,
            started_at_ms: row.started_at_ms,
            ended_at_ms: row.ended_at_ms,
            utc_offset_minutes: row.utc_offset_minutes,
            active_ms: row.active_ms,
            distance_m: row.distance_m,
            avg_heart_rate_bpm: row.avg_heart_rate_bpm,
            notes: row.notes,
            superseded_by: row.superseded_by.as_deref().map(parse_id).transpose()?,
        })
    }
}

impl Storage {
    pub async fn create_activity(&self, data: NewActivity, now_ms: i64) -> Result<ActivityDto, CoreError> {
        let activity = Activity::new(Uuid::now_v7(), data)?;
        let mut connection = self.writer.acquire().await?;
        insert_activity(&mut connection, &activity, now_ms).await?;
        drop(connection);
        self.activity(activity.id).await
    }

    pub async fn activity(&self, id: Uuid) -> Result<ActivityDto, CoreError> {
        find_activity(&mut *self.reader.acquire().await?, id).await
    }

    /// Newest first. The cursor is the start time and ID of the last item.
    pub async fn list_activities(
        &self,
        request: &ListActivitiesRequest,
    ) -> Result<Page<ActivityDto>, CoreError> {
        for (field, date) in [("fromDate", &request.from_date), ("toDate", &request.to_date)] {
            if date.len() != 10 || date.parse::<jiff::civil::Date>().is_err() {
                return Err(ValidationError { field, reason: "invalidDate" }.into());
            }
        }
        let (before_ms, before_id) = match &request.cursor {
            None => (i64::MAX, String::new()),
            Some(cursor) => cursor
                .split_once('_')
                .and_then(|(ms, id)| Some((ms.parse().ok()?, Uuid::parse_str(id).ok()?.to_string())))
                .ok_or(ValidationError { field: "cursor", reason: "invalid" })?,
        };
        let rows = sqlx::query_as::<_, Row>(
            "SELECT a.*, i.source_package FROM activity_sessions a
             LEFT JOIN imported_health_records i ON i.session_id = a.id AND i.record_type = 'EXERCISE'
             WHERE a.status = 'COMPLETED' AND a.local_date BETWEEN ?1 AND ?2
               AND (a.started_at_ms, a.id) < (?3, ?4)
             ORDER BY a.started_at_ms DESC, a.id DESC LIMIT ?5",
        )
        .bind(&request.from_date)
        .bind(&request.to_date)
        .bind(before_ms)
        .bind(before_id)
        .bind(PAGE_SIZE + 1)
        .fetch_all(&self.reader)
        .await?;
        let more = rows.len() as i64 > PAGE_SIZE;
        let items = rows
            .into_iter()
            .take(PAGE_SIZE as usize)
            .map(ActivityDto::try_from)
            .collect::<Result<Vec<_>, _>>()?;
        let next_cursor =
            items.last().filter(|_| more).map(|last| format!("{}_{}", last.started_at_ms, last.id));
        Ok(Page { items, next_cursor })
    }
}

pub(crate) async fn find_activity(
    connection: &mut SqliteConnection,
    id: Uuid,
) -> Result<ActivityDto, CoreError> {
    sqlx::query_as::<_, Row>(
        "SELECT a.*, i.source_package FROM activity_sessions a
         LEFT JOIN imported_health_records i ON i.session_id = a.id AND i.record_type = 'EXERCISE'
         WHERE a.id = ?1 AND a.status = 'COMPLETED'",
    )
    .bind(id.to_string())
    .fetch_optional(connection)
    .await?
    .ok_or(CoreError::NotFound)?
    .try_into()
}

pub(crate) async fn insert_activity(
    connection: &mut SqliteConnection,
    activity: &Activity,
    now_ms: i64,
) -> Result<(), CoreError> {
    let data = &activity.data;
    sqlx::query(
        "INSERT INTO activity_sessions (id, activity_type, title, source, status, started_at_ms, ended_at_ms,
           utc_offset_minutes, local_date, active_ms, distance_m, avg_heart_rate_bpm, notes,
           created_at_ms, updated_at_ms)
         VALUES (?1, ?2, ?3, ?4, 'COMPLETED', ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?13)",
    )
    .bind(activity.id.to_string())
    .bind(data.activity_type.as_str())
    .bind(&data.title)
    .bind(data.source.as_str())
    .bind(data.started_at_ms)
    .bind(data.ended_at_ms)
    .bind(data.utc_offset_minutes)
    .bind(activity.local_date())
    .bind(data.active_ms)
    .bind(data.distance_m)
    .bind(data.avg_heart_rate_bpm)
    .bind(&data.notes)
    .bind(now_ms)
    .execute(connection)
    .await?;
    Ok(())
}

/// Writes all values of a session that the person finished or changed.
pub(crate) async fn complete_activity(
    connection: &mut SqliteConnection,
    activity: &Activity,
    now_ms: i64,
) -> Result<(), CoreError> {
    update_imported_activity(connection, activity, now_ms).await?;
    sqlx::query("UPDATE activity_sessions SET status = 'COMPLETED', notes = ?2 WHERE id = ?1")
        .bind(activity.id.to_string())
        .bind(&activity.data.notes)
        .execute(connection)
        .await?;
    Ok(())
}

/// Replaces imported values and keeps the user's own notes.
pub(crate) async fn update_imported_activity(
    connection: &mut SqliteConnection,
    activity: &Activity,
    now_ms: i64,
) -> Result<(), CoreError> {
    let data = &activity.data;
    sqlx::query(
        "UPDATE activity_sessions SET activity_type = ?2, title = ?3, started_at_ms = ?4, ended_at_ms = ?5,
           utc_offset_minutes = ?6, local_date = ?7, active_ms = ?8, distance_m = ?9,
           avg_heart_rate_bpm = ?10, updated_at_ms = ?11
         WHERE id = ?1",
    )
    .bind(activity.id.to_string())
    .bind(data.activity_type.as_str())
    .bind(&data.title)
    .bind(data.started_at_ms)
    .bind(data.ended_at_ms)
    .bind(data.utc_offset_minutes)
    .bind(activity.local_date())
    .bind(data.active_ms)
    .bind(data.distance_m)
    .bind(data.avg_heart_rate_bpm)
    .bind(now_ms)
    .execute(connection)
    .await?;
    Ok(())
}

/// Counted sessions that share time with the given span and were not reviewed by the user.
pub(crate) async fn spans_overlapping(
    connection: &mut SqliteConnection,
    exclude: Uuid,
    start_ms: i64,
    end_ms: i64,
) -> Result<Vec<(Uuid, SessionSpan)>, CoreError> {
    let rows: Vec<(String, String, String, i64, i64, u8)> = sqlx::query_as(
        "SELECT id, activity_type, source, started_at_ms, ended_at_ms,
                (distance_m IS NOT NULL) + (avg_heart_rate_bpm IS NOT NULL)
         FROM activity_sessions
         WHERE status = 'COMPLETED' AND superseded_by IS NULL AND overlap_reviewed = 0
           AND id <> ?1 AND started_at_ms < ?3 AND ended_at_ms > ?2
         ORDER BY created_at_ms, id",
    )
    .bind(exclude.to_string())
    .bind(start_ms)
    .bind(end_ms)
    .fetch_all(connection)
    .await?;
    rows.into_iter()
        .map(|(id, kind, source, start_ms, end_ms, metric_count)| {
            Ok((
                parse_id(&id)?,
                SessionSpan {
                    activity_type: ActivityType::parse(&kind).ok_or(CoreError::Corrupt("activity type"))?,
                    source: DataSource::parse(&source).ok_or(CoreError::Corrupt("source"))?,
                    start_ms,
                    end_ms,
                    metric_count,
                },
            ))
        })
        .collect()
}
