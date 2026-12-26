//! Reads all fitness records from the database and makes their values fit for the file.

use std::collections::HashMap;

use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};
use sqlx::{Column, Row, SqliteConnection, TypeInfo, ValueRef, sqlite::SqliteRow};
use uuid::Uuid;

use super::format::{ActivityRow, Archive, RemindersRow};
use crate::CoreError;

/// A row by the names of the file. A column whose name ends with `?` is true or false.
type Fields = Map<String, Value>;

fn fields(row: &SqliteRow) -> Result<Fields, sqlx::Error> {
    let mut fields = Fields::new();
    for (i, column) in row.columns().iter().enumerate() {
        let raw = row.try_get_raw(i)?;
        let kind = raw.type_info();
        let value = match kind.name() {
            _ if raw.is_null() => Value::Null,
            "INTEGER" => json!(row.try_get_unchecked::<i64, _>(i)?),
            "REAL" => json!(row.try_get_unchecked::<f64, _>(i)?),
            "TEXT" => json!(row.try_get_unchecked::<String, _>(i)?),
            // Nothing that this app stores. The record is then left out.
            _ => json!([]),
        };
        let (name, value) = match (column.name().strip_suffix('?'), value.as_i64()) {
            (Some(name), Some(number)) => (name, json!(number != 0)),
            (name, _) => (name.unwrap_or(column.name()), value),
        };
        fields.insert(camel(name), value);
    }
    Ok(fields)
}

fn camel(name: &str) -> String {
    let mut words = name.split('_');
    let first = words.next().unwrap_or_default().to_owned();
    words.fold(first, |text, word| {
        let mut letters = word.chars();
        letters.next().map_or(text.clone(), |c| text + &c.to_uppercase().to_string() + letters.as_str())
    })
}

async fn rows(connection: &mut SqliteConnection, sql: &'static str) -> Result<Vec<Fields>, CoreError> {
    let rows = sqlx::query(sql).fetch_all(connection).await?;
    Ok(rows.iter().map(fields).collect::<Result<_, _>>()?)
}

/// Rows that belong to others, by the column `parent`, in the order of the query.
struct Children(HashMap<String, Vec<Value>>);

impl Children {
    async fn read(connection: &mut SqliteConnection, sql: &'static str) -> Result<Self, CoreError> {
        Ok(Self::of(rows(connection, sql).await?))
    }

    fn of(rows: Vec<Fields>) -> Self {
        let mut children: HashMap<String, Vec<Value>> = HashMap::new();
        for mut row in rows {
            let Some(Value::String(parent)) = row.remove("parent") else { continue };
            // A list of single values: the days of a habit, or the muscles of a quick log.
            let single = ["localDate", "muscleGroup"].into_iter().find(|name| row.contains_key(*name));
            let value = match single.filter(|_| row.len() == 1) {
                Some(name) => row.remove(name).unwrap_or_default(),
                None => Value::Object(row),
            };
            children.entry(parent).or_default().push(value);
        }
        Self(children)
    }

    fn take(&mut self, parent: &Fields) -> Vec<Value> {
        parent.get("id").and_then(Value::as_str).and_then(|id| self.0.remove(id)).unwrap_or_default()
    }
}

/// What was read, and the number of records that this app could not have written.
pub struct Collected {
    pub archive: Archive,
    pub damaged: u32,
    /// Built-in and own exercises: the key or the name.
    pub exercise_names: HashMap<Uuid, String>,
}

struct Reader<'a> {
    connection: &'a mut SqliteConnection,
    damaged: u32,
}

impl Reader<'_> {
    fn parse<T: DeserializeOwned>(&mut self, rows: impl IntoIterator<Item = Fields>) -> Vec<T> {
        let mut parsed = Vec::new();
        for row in rows {
            match serde_json::from_value(Value::Object(row)) {
                Ok(row) => parsed.push(row),
                Err(_) => self.damaged += 1,
            }
        }
        parsed
    }

    async fn simple<T: DeserializeOwned>(&mut self, sql: &'static str) -> Result<Vec<T>, CoreError> {
        let rows = rows(self.connection, sql).await?;
        Ok(self.parse(rows))
    }

    /// Records with one or more lists below them.
    async fn nested<T: DeserializeOwned>(
        &mut self,
        sql: &'static str,
        lists: &[(&str, &'static str)],
    ) -> Result<Vec<T>, CoreError> {
        let mut rows = rows(self.connection, sql).await?;
        for (name, sql) in lists {
            let mut children = Children::read(self.connection, sql).await?;
            for row in &mut rows {
                let list = children.take(row);
                row.insert((*name).to_owned(), Value::Array(list));
            }
        }
        Ok(self.parse(rows))
    }

    async fn activities(&mut self) -> Result<Vec<ActivityRow>, CoreError> {
        let mut activities = rows(
            self.connection,
            "SELECT id, activity_type, title, source, started_at_ms, ended_at_ms, utc_offset_minutes, active_ms,
               distance_m, avg_heart_rate_bpm, notes, superseded_by, overlap_reviewed AS 'overlap_reviewed?',
               schedule_id, occurrence_date, created_at_ms, updated_at_ms, session_type
             FROM activity_sessions WHERE status = 'COMPLETED' ORDER BY created_at_ms, id",
        )
        .await?;
        let mut sets = Children::read(
            self.connection,
            "SELECT s.workout_exercise_id AS parent, s.id, s.reps, s.weight_g, s.completed_at_ms
             FROM workout_sets s JOIN workout_exercises w ON w.id = s.workout_exercise_id
             ORDER BY s.workout_exercise_id, s.position",
        )
        .await?;
        let mut exercises = rows(
            self.connection,
            "SELECT session_id AS parent, id, exercise_id, target_sets, target_reps, rest_seconds
             FROM workout_exercises ORDER BY session_id, position",
        )
        .await?;
        for exercise in &mut exercises {
            let sets = sets.take(exercise);
            exercise.insert("sets".into(), Value::Array(sets));
        }
        let mut gym = Children::of(exercises);
        let mut splits = Children::read(
            self.connection,
            "SELECT session_id AS parent, distance_m, active_ms, pace_s_per_km, has_gap AS 'has_gap?'
             FROM run_splits ORDER BY session_id, position",
        )
        .await?;
        let mut runs = rows(
            self.connection,
            "SELECT session_id AS id, gap_ms, no_signal_ms, rejected_points, route_deleted_at_ms,
               (SELECT COUNT(*) FROM route_points p WHERE p.session_id = r.session_id) AS points
             FROM running_sessions r",
        )
        .await?;
        for run in &mut runs {
            let splits = splits.take(run);
            run.insert("splits".into(), Value::Array(splits));
            let id = run.remove("id").unwrap_or_default();
            run.insert("parent".into(), id);
        }
        let mut runs = Children::of(runs);
        let mut origins = Children::read(
            self.connection,
            "SELECT session_id AS parent, external_id, source_package, source_name, source_device,
               source_device_kind, start_ms, end_ms, external_modified_ms, imported_at_ms, removed_at_source_ms
             FROM imported_health_records WHERE session_id IS NOT NULL",
        )
        .await?;
        let mut muscles = Children::read(
            self.connection,
            "SELECT session_id AS parent, muscle_group FROM session_muscles ORDER BY session_id, muscle_group",
        )
        .await?;
        let mut photos = Children::read(
            self.connection,
            "SELECT session_id AS parent, id, width, height FROM workout_photos",
        )
        .await?;
        for activity in &mut activities {
            let muscles = muscles.take(activity);
            activity.insert("muscles".into(), Value::Array(muscles));
            let photo = photos.take(activity).pop().unwrap_or_default();
            activity.insert("photo".into(), photo);
            let gym = gym.take(activity);
            activity.insert("gym".into(), Value::Array(gym));
            let run = runs.take(activity).pop().unwrap_or_default();
            activity.insert("run".into(), run);
            let origin = origins.take(activity).pop().unwrap_or_default();
            activity.insert("origin".into(), origin);
            let plan = activity.remove("scheduleId").unwrap_or_default();
            let date = activity.remove("occurrenceDate").unwrap_or_default();
            let occurrence = if plan.is_null() || date.is_null() {
                Value::Null
            } else {
                json!({ "scheduleId": plan, "originalDate": date })
            };
            activity.insert("occurrence".into(), occurrence);
        }
        Ok(self.parse(activities))
    }
}

/// Everything except route points. Call it in a transaction, so that the result shows one moment.
pub async fn collect(connection: &mut SqliteConnection) -> Result<Collected, CoreError> {
    let mut reader = Reader { connection, damaged: 0 };
    let mut archive = Archive {
        activities: reader.activities().await?,
        exercises: reader
            .simple(
                "SELECT id, name, muscle_group, archived_at_ms, created_at_ms, updated_at_ms
                 FROM exercises WHERE is_custom = 1 ORDER BY created_at_ms, id",
            )
            .await?,
        routines: reader
            .nested(
                "SELECT id, name, archived_at_ms, created_at_ms, updated_at_ms
                 FROM gym_routines ORDER BY created_at_ms, id",
                &[(
                    "exercises",
                    "SELECT routine_id AS parent, id, exercise_id, target_sets, target_reps, rest_seconds
                     FROM gym_routine_exercises ORDER BY routine_id, position",
                )],
            )
            .await?,
        plans: reader
            .nested(
                "SELECT id, title, activity_type, routine_id, is_rest_day AS 'is_rest_day?', start_date, end_date,
                   local_time, weekday_mask, planned_minutes, reminder_minutes_before, created_at_ms, updated_at_ms
                 FROM workout_schedules WHERE cancelled_at_ms IS NULL ORDER BY created_at_ms, id",
                &[
                    (
                        "changes",
                        "SELECT schedule_id AS parent, original_date,
                           CASE action WHEN 'MOVE' THEN new_date END AS new_date,
                           CASE action WHEN 'MOVE' THEN new_local_time END AS new_local_time
                         FROM schedule_exceptions ORDER BY schedule_id, original_date",
                    ),
                    (
                        "done",
                        "SELECT schedule_id AS parent, original_date, done_at_ms
                         FROM occurrences_done ORDER BY schedule_id, original_date",
                    ),
                ],
            )
            .await?,
        goals: reader
            .simple(
                "SELECT id, kind, target, paused AS 'paused?', effective_from, effective_to, created_at_ms
                 FROM fitness_goals ORDER BY created_at_ms, id",
            )
            .await?,
        habits: reader
            .nested(
                "SELECT id, name, days_per_week, archived_at_ms, created_at_ms, updated_at_ms
                 FROM habits ORDER BY created_at_ms, id",
                &[(
                    "days",
                    "SELECT habit_id AS parent, local_date FROM habit_days ORDER BY habit_id, local_date",
                )],
            )
            .await?,
        steps: reader
            .simple("SELECT local_date, steps, updated_at_ms FROM daily_steps ORDER BY local_date")
            .await?,
        reminders: None,
        coach: None,
        personal: None,
        deleted_imports: reader
            .simple(
                "SELECT external_id, source_package, source_name, source_device, source_device_kind, start_ms,
                   end_ms, external_modified_ms, imported_at_ms, removed_at_source_ms
                 FROM imported_health_records WHERE session_id IS NULL ORDER BY imported_at_ms, external_id",
            )
            .await?,
    };
    let reminders: Vec<RemindersRow> =
        reader.simple("SELECT enabled AS 'enabled?', quiet_from, quiet_until FROM reminder_settings").await?;
    archive.reminders = reminders.into_iter().next();
    let damaged = reader.damaged;
    archive.coach = super::coach::collect(connection).await?;
    archive.personal = super::personal::collect(connection).await?;
    let names: Vec<(String, String)> =
        sqlx::query_as("SELECT id, name FROM exercises").fetch_all(connection).await?;
    let exercise_names =
        names.into_iter().filter_map(|(id, name)| Some((Uuid::parse_str(&id).ok()?, name))).collect();
    clean(&mut archive);
    Ok(Collected { archive, damaged, exercise_names })
}

/// Other apps can deliver control characters, and a text of the file has none.
fn clean(archive: &mut Archive) {
    for activity in &mut archive.activities {
        optional(&mut activity.title);
        optional(&mut activity.notes);
    }
    for exercise in &mut archive.exercises {
        required(&mut exercise.name);
    }
    for routine in &mut archive.routines {
        required(&mut routine.name);
    }
    for plan in archive.plans.iter_mut().filter(|plan| !plan.is_rest_day || !plan.title.is_empty()) {
        required(&mut plan.title);
    }
    for habit in &mut archive.habits {
        required(&mut habit.name);
    }
    straighten(&mut archive.activities);
}

fn plain(text: &str) -> String {
    let text: String = text.chars().map(|c| if c.is_control() && c != '\n' { ' ' } else { c }).collect();
    text.trim().to_owned()
}

fn optional(text: &mut Option<String>) {
    *text = text.take().map(|text| plain(&text)).filter(|text| !text.is_empty());
}

fn required(text: &mut String) {
    *text = plain(text);
    if text.is_empty() {
        "?".clone_into(text);
    }
}

/// A replaced activity points to the last one of a chain. A link to nothing is dropped.
fn straighten(activities: &mut [ActivityRow]) {
    let links: HashMap<Uuid, Option<Uuid>> = activities.iter().map(|a| (a.id, a.superseded_by)).collect();
    for activity in activities.iter_mut().filter(|a| a.superseded_by.is_some()) {
        let mut next = activity.superseded_by;
        let mut last = None;
        // A circle ends after as many steps as there are activities, and is dropped as well.
        for _ in 0..=links.len() {
            let Some(id) = next else { break };
            let Some(after) = links.get(&id) else { break };
            (last, next) = (Some(id), *after);
        }
        activity.superseded_by = last.filter(|_| next.is_none());
        if activity.superseded_by.is_none() {
            activity.overlap_reviewed = false;
        }
    }
}
