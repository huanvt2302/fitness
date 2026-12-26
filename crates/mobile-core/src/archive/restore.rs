//! Adds what is missing on this phone. A record with the same ID on the phone always wins, with everything
//! below it.

use std::{collections::HashSet, fs::File, io::BufReader};

use fitness_contracts::{DataCounts, GoalKind};
use serde::Serialize;
use serde_json::{Map, Value, json};
use sqlx::{AssertSqlSafe, QueryBuilder, Sqlite, SqliteConnection, sqlite::SqliteArguments};
use uuid::Uuid;

use super::{
    format::{ActivityRow, Archive, OriginRow, RunRow, WorkoutRow, count},
    gpx,
    read::Content,
};
use crate::{CoreError, Now, overlap, plans};

const MAX_PLANS: usize = 50;
const MAX_HABITS: i64 = 20;
/// SQLite allows 32,766 values for one statement. Six for each point.
const POINTS_AT_ONCE: usize = 1000;

/// The fields of a record that have a column of the same name.
fn columns(row: &impl Serialize, without: &[&str]) -> Result<Map<String, Value>, CoreError> {
    let Ok(Value::Object(mut fields)) = serde_json::to_value(row) else {
        return Err(CoreError::Corrupt("record"));
    };
    fields.retain(|name, _| !without.contains(&name.as_str()));
    Ok(fields)
}

fn snake(name: &str) -> String {
    let letters =
        name.chars().flat_map(|c| c.is_uppercase().then_some('_').into_iter().chain(c.to_lowercase()));
    letters.collect()
}

/// The names come from the types of this program, never from a file.
async fn insert(
    connection: &mut SqliteConnection,
    table: &'static str,
    fields: Map<String, Value>,
) -> Result<(), CoreError> {
    let names: Vec<String> = fields.keys().map(|name| snake(name)).collect();
    let places = vec!["?"; names.len()].join(", ");
    let sql = format!("INSERT INTO {table} ({}) VALUES ({places})", names.join(", "));
    let mut query = sqlx::query::<Sqlite>(AssertSqlSafe(sql));
    for value in fields.into_values() {
        query = bind(query, value)?;
    }
    query.execute(connection).await?;
    Ok(())
}

type Query<'q> = sqlx::query::Query<'q, Sqlite, SqliteArguments>;

fn bind(query: Query<'_>, value: Value) -> Result<Query<'_>, CoreError> {
    Ok(match value {
        Value::Null => query.bind(None::<i64>),
        Value::Bool(value) => query.bind(value),
        Value::String(text) => query.bind(text),
        Value::Number(number) => match (number.as_i64(), number.as_f64()) {
            (Some(whole), _) => query.bind(whole),
            (None, Some(real)) => query.bind(real),
            _ => return Err(CoreError::Corrupt("number")),
        },
        _ => return Err(CoreError::Corrupt("value")),
    })
}

macro_rules! with {
    ($fields:expr, $($name:literal: $value:expr),+ $(,)?) => {{
        let mut fields = $fields;
        $( fields.insert($name.to_owned(), json!($value)); )+
        fields
    }};
}

async fn known(connection: &mut SqliteConnection, sql: &'static str) -> Result<HashSet<String>, CoreError> {
    let ids: Vec<String> = sqlx::query_scalar(sql).fetch_all(connection).await?;
    Ok(ids.into_iter().collect())
}

/// Call it in a transaction, which any error must undo. Without `write_files`, only the numbers are right.
pub async fn restore(
    tx: &mut SqliteConnection,
    now: &Now,
    content: &Content,
    write_files: bool,
) -> Result<DataCounts, CoreError> {
    let Content { archive, routes, photos, .. } = content;
    let had_activities: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM activity_sessions WHERE status = 'COMPLETED')")
            .fetch_one(&mut *tx)
            .await?;
    let mut added = DataCounts::default();
    exercises_and_plans(tx, archive, &mut added).await?;

    let sessions = known(tx, "SELECT id FROM activity_sessions").await?;
    let imported = known(tx, "SELECT external_id FROM imported_health_records").await?;
    let mut new: Vec<&ActivityRow> = archive
        .activities
        .iter()
        .filter(|a| !sessions.contains(&a.id.to_string()))
        .filter(|a| a.origin.as_ref().is_none_or(|origin| !imported.contains(&origin.external_id)))
        .collect();
    for activity in &new {
        add_activity(tx, activity, &mut added).await?;
        if let Some(path) = routes.get(&activity.id).filter(|_| write_files) {
            add_route(tx, activity.id, path).await?;
        }
        if let Some(photo) = activity.photo.as_ref().filter(|_| write_files) {
            let path = photos.get(&photo.id).ok_or(CoreError::Corrupt("photo"))?;
            sqlx::query(
                "INSERT INTO workout_photos (session_id, id, width, height, jpeg) VALUES (?1, ?2, ?3, ?4, ?5)",
            )
            .bind(activity.id.to_string())
            .bind(photo.id.to_string())
            .bind(photo.width)
            .bind(photo.height)
            .bind(std::fs::read(path)?)
            .execute(&mut *tx)
            .await?;
        }
    }
    link(tx, &new).await?;
    if had_activities {
        new.sort_by_key(|a| (a.started_at_ms, a.id));
        for activity in new.iter().filter(|a| !a.overlap_reviewed) {
            overlap::resolve(tx, activity.id).await?;
        }
    }
    for origin in &archive.deleted_imports {
        if !imported.contains(&origin.external_id) {
            add_origin(tx, origin, None).await?;
        }
    }
    goals_and_days(tx, archive, &mut added).await?;

    if let Some(row) = &archive.coach {
        super::coach::restore(tx, row).await?;
    }
    super::personal::restore(tx, archive, now.wall_ms).await?;

    let board = plans::Board::load(tx, now).await?;
    let open = board.plans.iter().filter(|plan| !plans::has_ended(&plan.schedule, board.today)).count();
    if added.plans > 0 && open > MAX_PLANS {
        return Err(CoreError::ConflictIn("plans", "limit"));
    }
    let habits: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM habits WHERE archived_at_ms IS NULL")
        .fetch_one(&mut *tx)
        .await?;
    if added.habits > 0 && habits > MAX_HABITS {
        return Err(CoreError::ConflictIn("habits", "limit"));
    }
    Ok(added)
}

async fn exercises_and_plans(
    tx: &mut SqliteConnection,
    archive: &Archive,
    added: &mut DataCounts,
) -> Result<(), CoreError> {
    let exercises = known(tx, "SELECT id FROM exercises").await?;
    for row in archive.exercises.iter().filter(|row| !exercises.contains(&row.id.to_string())) {
        insert(tx, "exercises", with!(columns(row, &[])?, "isCustom": true)).await?;
        added.exercises += 1;
    }
    let routines = known(tx, "SELECT id FROM gym_routines").await?;
    for row in archive.routines.iter().filter(|row| !routines.contains(&row.id.to_string())) {
        insert(tx, "gym_routines", columns(row, &["exercises"])?).await?;
        for (position, exercise) in row.exercises.iter().enumerate() {
            let fields = with!(columns(exercise, &[])?, "routineId": row.id, "position": position);
            insert(tx, "gym_routine_exercises", fields).await?;
        }
        added.routines += 1;
    }
    let plans = known(tx, "SELECT id FROM workout_schedules").await?;
    for row in archive.plans.iter().filter(|row| !plans.contains(&row.id.to_string())) {
        insert(tx, "workout_schedules", columns(row, &["changes", "done"])?).await?;
        for change in &row.changes {
            let action = if change.new_date.is_some() { "MOVE" } else { "SKIP" };
            let fields = with!(columns(change, &[])?, "scheduleId": row.id, "action": action);
            insert(tx, "schedule_exceptions", fields).await?;
        }
        for done in &row.done {
            insert(tx, "occurrences_done", with!(columns(done, &[])?, "scheduleId": row.id)).await?;
        }
        added.plans += 1;
    }
    Ok(())
}

async fn add_activity(
    tx: &mut SqliteConnection,
    row: &ActivityRow,
    added: &mut DataCounts,
) -> Result<(), CoreError> {
    let nested = ["gym", "run", "origin", "occurrence", "supersededBy", "muscles", "photo"];
    let fields = with!(
        columns(row, &nested)?,
        "status": "COMPLETED",
        "localDate": fitness_domain::activity::local_date(row.started_at_ms, row.utc_offset_minutes),
        "scheduleId": row.occurrence.as_ref().map(|plan| plan.schedule_id),
        "occurrenceDate": row.occurrence.as_ref().map(|plan| &plan.original_date),
    );
    insert(tx, "activity_sessions", fields).await?;
    added.activities += 1;
    for group in &row.muscles {
        let fields = with!(Map::new(), "sessionId": row.id, "muscleGroup": group);
        insert(tx, "session_muscles", fields).await?;
    }
    for (position, workout) in row.gym.iter().enumerate() {
        add_workout(tx, row.id, position, workout).await?;
        added.sets += count(workout.sets.len());
    }
    if let Some(run) = &row.run {
        add_run(tx, row, run).await?;
        added.routes += u32::from(run.points > 0);
    }
    if let Some(origin) = &row.origin {
        add_origin(tx, origin, Some(row.id)).await?;
    }
    Ok(())
}

async fn add_workout(
    tx: &mut SqliteConnection,
    session: Uuid,
    position: usize,
    row: &WorkoutRow,
) -> Result<(), CoreError> {
    let fields = with!(columns(row, &["sets"])?, "sessionId": session, "position": position);
    insert(tx, "workout_exercises", fields).await?;
    for (position, set) in row.sets.iter().enumerate() {
        let fields = with!(columns(set, &[])?, "workoutExerciseId": row.id, "position": position);
        insert(tx, "workout_sets", fields).await?;
    }
    Ok(())
}

/// `recorder_state` and `current_segment` are read only while a run is open.
async fn add_run(tx: &mut SqliteConnection, activity: &ActivityRow, run: &RunRow) -> Result<(), CoreError> {
    let fields = with!(
        columns(run, &["points", "splits"])?,
        "sessionId": activity.id,
        "recorderState": "{}",
        "acceptedPoints": run.points,
        "updatedAtMs": activity.updated_at_ms,
    );
    insert(tx, "running_sessions", fields).await?;
    for (position, split) in (1..).zip(&run.splits) {
        let position: u32 = position;
        let fields = with!(columns(split, &[])?, "sessionId": activity.id, "position": position);
        insert(tx, "run_splits", fields).await?;
    }
    Ok(())
}

/// `restored`: Health Connect on this phone may not know this record, and that does not mean it was deleted.
async fn add_origin(
    tx: &mut SqliteConnection,
    row: &OriginRow,
    session: Option<Uuid>,
) -> Result<(), CoreError> {
    let fields = with!(
        columns(row, &[])?,
        "recordType": "EXERCISE",
        "sessionId": session,
        "restored": session.is_some(),
    );
    insert(tx, "imported_health_records", fields).await
}

async fn add_route(tx: &mut SqliteConnection, run: Uuid, path: &std::path::Path) -> Result<(), CoreError> {
    let mut points = Vec::new();
    gpx::read(BufReader::new(File::open(path)?), |point| {
        points.push(point);
        true
    })
    .ok_or(CoreError::Corrupt("route"))?;
    let id = run.to_string();
    for (part, points) in points.chunks(POINTS_AT_ONCE).enumerate() {
        let mut query = QueryBuilder::<Sqlite>::new(
            "INSERT INTO route_points (session_id, seq, segment, recorded_at_ms, latitude, longitude, altitude_m) ",
        );
        let first = part * POINTS_AT_ONCE;
        query.push_values(points.iter().enumerate(), |mut row, (i, point)| {
            row.push_bind(&id)
                .push_bind(i64::try_from(first + i).unwrap_or(i64::MAX))
                .push_bind(point.segment)
                .push_bind(point.recorded_at_ms)
                .push_bind(point.latitude)
                .push_bind(point.longitude)
                .push_bind(point.altitude_m);
        });
        query.build().execute(&mut *tx).await?;
    }
    sqlx::query("UPDATE running_sessions SET current_segment = ?2 WHERE session_id = ?1")
        .bind(id)
        .bind(points.last().map_or(0, |point| point.segment))
        .execute(tx)
        .await?;
    Ok(())
}

/// A link always leads to a counted activity. The one on this phone may itself be replaced by another.
async fn link(tx: &mut SqliteConnection, new: &[&ActivityRow]) -> Result<(), CoreError> {
    for activity in new {
        let Some(target) = activity.superseded_by else { continue };
        let counted: Option<String> = sqlx::query_scalar(
            "SELECT COALESCE(superseded_by, id) FROM activity_sessions WHERE id = ?1 AND status = 'COMPLETED'",
        )
        .bind(target.to_string())
        .fetch_optional(&mut *tx)
        .await?;
        sqlx::query(
            "UPDATE activity_sessions SET superseded_by = ?2, overlap_reviewed = overlap_reviewed AND ?2 IS NOT NULL
             WHERE id = ?1",
        )
        .bind(activity.id.to_string())
        .bind(counted)
        .execute(&mut *tx)
        .await?;
    }
    Ok(())
}

async fn goals_and_days(
    tx: &mut SqliteConnection,
    archive: &Archive,
    added: &mut DataCounts,
) -> Result<(), CoreError> {
    let kinds = known(tx, "SELECT DISTINCT kind FROM fitness_goals").await?;
    let is_new = |kind: &GoalKind| crate::text::choice(kind).map(|kind| !kinds.contains(&kind));
    for row in &archive.goals {
        if is_new(&row.kind)? {
            insert(tx, "fitness_goals", columns(row, &[])?).await?;
            added.goals += 1;
        }
    }
    let habits = known(tx, "SELECT id FROM habits").await?;
    for row in archive.habits.iter().filter(|row| !habits.contains(&row.id.to_string())) {
        insert(tx, "habits", columns(row, &["days"])?).await?;
        for day in &row.days {
            insert(tx, "habit_days", with!(Map::new(), "habitId": row.id, "localDate": day)).await?;
        }
        added.habits += 1;
    }
    let days = known(tx, "SELECT local_date FROM daily_steps").await?;
    for row in archive.steps.iter().filter(|row| !days.contains(&row.local_date)) {
        insert(tx, "daily_steps", columns(row, &[])?).await?;
        added.step_days += 1;
    }
    let has_reminders: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM reminder_settings)").fetch_one(&mut *tx).await?;
    if let Some(row) = archive.reminders.as_ref().filter(|_| !has_reminders) {
        insert(tx, "reminder_settings", with!(columns(row, &[])?, "id": 1)).await?;
    }
    Ok(())
}
