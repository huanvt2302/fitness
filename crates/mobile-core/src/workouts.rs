//! The open timer or gym workout. Its clock is two readings in the database, so it needs no service and survives the
//! end of the app and a restart of the phone.

use fitness_contracts::{
    ActiveSession, ActivityDetail, GymStartRequest, OccurrenceRef, RunState, SessionFinishRequest,
    SessionRequest, SessionType, TimerStartRequest,
};
use fitness_domain::{
    Activity, ActivityType, DataSource, NewActivity,
    activity::{MAX_TITLE_CHARS, local_date},
    stopwatch::{Reading, Stopwatch},
};
use sqlx::SqliteConnection;
use uuid::Uuid;

use crate::{
    CoreError, Now, Storage,
    activities::detail,
    coach, gym,
    overlap::resolve,
    plans,
    storage::complete_activity,
    text::{choice, id, invalid, name},
};

/// At most one run, timer or gym workout is open.
pub(crate) const ACTIVITY_OPEN: CoreError = CoreError::ConflictIn("activity", "open");

/// The database refuses a second open activity.
pub(crate) fn or_open(error: sqlx::Error) -> CoreError {
    match &error {
        sqlx::Error::Database(db) if db.is_unique_violation() => ACTIVITY_OPEN,
        _ => error.into(),
    }
}

struct Open {
    id: Uuid,
    source: DataSource,
    activity_type: ActivityType,
    title: Option<String>,
    started_at_ms: i64,
    utc_offset_minutes: i32,
    occurrence: Option<OccurrenceRef>,
    watch: Stopwatch,
}

#[derive(sqlx::FromRow)]
struct Row {
    id: String,
    source: String,
    activity_type: String,
    title: Option<String>,
    started_at_ms: i64,
    utc_offset_minutes: i32,
    schedule_id: Option<String>,
    occurrence_date: Option<String>,
    running: bool,
    active_ms: i64,
    paused_ms: i64,
    since_wall_ms: i64,
    since_mono_ms: i64,
    since_boot: i64,
    uncertain: bool,
}

pub(crate) fn occurrence(
    schedule_id: Option<&str>,
    original_date: Option<String>,
) -> Result<Option<OccurrenceRef>, CoreError> {
    let (Some(plan), Some(original_date)) = (schedule_id, original_date) else { return Ok(None) };
    Ok(Some(OccurrenceRef { schedule_id: id(plan)?, original_date }))
}

/// Reads the open session, and saves its clock when the phone was restarted or its time was changed.
async fn load(tx: &mut SqliteConnection, now: &Now) -> Result<Option<Open>, CoreError> {
    let row: Option<Row> = sqlx::query_as(
        "SELECT a.id, source, activity_type, title, started_at_ms, utc_offset_minutes, schedule_id,
           occurrence_date, running, t.active_ms, t.paused_ms, since_wall_ms, since_mono_ms, since_boot, uncertain
         FROM open_timers t JOIN activity_sessions a ON a.id = t.session_id",
    )
    .fetch_optional(&mut *tx)
    .await?;
    let Some(row) = row else { return Ok(None) };
    let since = Reading { wall_ms: row.since_wall_ms, mono_ms: row.since_mono_ms, boot: row.since_boot };
    let mut open = Open {
        id: id(&row.id)?,
        source: DataSource::parse(&row.source).ok_or(CoreError::Corrupt("source"))?,
        activity_type: ActivityType::parse(&row.activity_type).ok_or(CoreError::Corrupt("activity type"))?,
        title: row.title,
        started_at_ms: row.started_at_ms,
        utc_offset_minutes: row.utc_offset_minutes,
        occurrence: occurrence(row.schedule_id.as_deref(), row.occurrence_date)?,
        watch: Stopwatch {
            running: row.running,
            active_ms: row.active_ms,
            paused_ms: row.paused_ms,
            since,
            uncertain: row.uncertain,
        },
    };
    if open.watch.check(now.reading()) {
        save_watch(tx, open.id, &open.watch, now).await?;
    }
    Ok(Some(open))
}

async fn expect(tx: &mut SqliteConnection, now: &Now, id: Uuid) -> Result<Open, CoreError> {
    load(tx, now).await?.filter(|open| open.id == id).ok_or(CoreError::NotFound)
}

async fn save_watch(
    tx: &mut SqliteConnection,
    id: Uuid,
    watch: &Stopwatch,
    now: &Now,
) -> Result<(), CoreError> {
    sqlx::query(
        "INSERT INTO open_timers (session_id, running, active_ms, paused_ms, since_wall_ms, since_mono_ms,
           since_boot, uncertain) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
         ON CONFLICT (session_id) DO UPDATE SET running = excluded.running, active_ms = excluded.active_ms,
           paused_ms = excluded.paused_ms, since_wall_ms = excluded.since_wall_ms,
           since_mono_ms = excluded.since_mono_ms, since_boot = excluded.since_boot,
           uncertain = excluded.uncertain",
    )
    .bind(id.to_string())
    .bind(watch.running)
    .bind(watch.active_ms)
    .bind(watch.paused_ms)
    .bind(watch.since.wall_ms)
    .bind(watch.since.mono_ms)
    .bind(watch.since.boot)
    .bind(watch.uncertain)
    .execute(&mut *tx)
    .await?;
    sqlx::query("UPDATE activity_sessions SET status = ?2, updated_at_ms = ?3 WHERE id = ?1")
        .bind(id.to_string())
        .bind(if watch.running { "RECORDING" } else { "PAUSED" })
        .bind(now.wall_ms)
        .execute(tx)
        .await?;
    Ok(())
}

async fn view(tx: &mut SqliteConnection, now: &Now, open: Open) -> Result<ActiveSession, CoreError> {
    let gym = if open.source == DataSource::Gym { Some(gym::workout(tx, now, open.id).await?) } else { None };
    Ok(ActiveSession {
        session_id: open.id,
        source: open.source.into(),
        activity_type: open.activity_type.into(),
        title: open.title,
        state: if open.watch.running { RunState::Recording } else { RunState::Paused },
        started_at_ms: open.started_at_ms,
        active_ms: open.watch.active_ms(now.reading()),
        time_uncertain: open.watch.uncertain,
        occurrence: open.occurrence,
        gym,
    })
}

pub async fn session_current(storage: &Storage, now: &Now) -> Result<Option<ActiveSession>, CoreError> {
    let mut tx = storage.writer().begin().await?;
    let session = match load(&mut tx, now).await? {
        Some(open) => Some(view(&mut tx, now, open).await?),
        None => None,
    };
    tx.commit().await?;
    Ok(session)
}

struct New<'a> {
    source: DataSource,
    activity_type: ActivityType,
    title: Option<&'a str>,
    occurrence: Option<&'a OccurrenceRef>,
    utc_offset_minutes: i32,
}

async fn begin(tx: &mut SqliteConnection, now: &Now, new: New<'_>) -> Result<Uuid, CoreError> {
    if !(-18 * 60..=18 * 60).contains(&new.utc_offset_minutes) {
        return invalid("utcOffsetMinutes", "outOfRange");
    }
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO activity_sessions (id, activity_type, title, source, status, started_at_ms,
           utc_offset_minutes, local_date, schedule_id, occurrence_date, created_at_ms, updated_at_ms)
         VALUES (?1, ?2, ?3, ?4, 'RECORDING', ?5, ?6, ?7, ?8, ?9, ?5, ?5)",
    )
    .bind(id.to_string())
    .bind(new.activity_type.as_str())
    .bind(new.title)
    .bind(new.source.as_str())
    .bind(now.wall_ms)
    .bind(new.utc_offset_minutes)
    .bind(local_date(now.wall_ms, new.utc_offset_minutes))
    .bind(new.occurrence.map(|o| o.schedule_id.to_string()))
    .bind(new.occurrence.map(|o| &o.original_date))
    .execute(&mut *tx)
    .await
    .map_err(or_open)?;
    save_watch(tx, id, &Stopwatch::start(now.reading()), now).await?;
    Ok(id)
}

/// The planned title, after checking that the plan has this workout.
async fn planned_title(
    tx: &mut SqliteConnection,
    now: &Now,
    occurrence: Option<&OccurrenceRef>,
) -> Result<Option<String>, CoreError> {
    match occurrence {
        Some(occurrence) => Ok(Some(plans::link(tx, now, occurrence).await?)),
        None => Ok(None),
    }
}

pub async fn timer_start(
    storage: &Storage,
    now: &Now,
    request: TimerStartRequest,
) -> Result<ActiveSession, CoreError> {
    let title = request.title.as_deref().map(str::trim).filter(|title| !title.is_empty());
    let title = title.map(|title| name(title, MAX_TITLE_CHARS, "title")).transpose()?;
    let mut tx = storage.writer().begin().await?;
    let planned = planned_title(&mut tx, now, request.occurrence.as_ref()).await?;
    let title = title.or(planned);
    let new = New {
        source: DataSource::Timer,
        activity_type: request.activity_type.into(),
        title: title.as_deref(),
        occurrence: request.occurrence.as_ref(),
        utc_offset_minutes: request.utc_offset_minutes,
    };
    let id = begin(&mut tx, now, new).await?;
    let open = expect(&mut tx, now, id).await?;
    let session = view(&mut tx, now, open).await?;
    tx.commit().await?;
    Ok(session)
}

pub async fn gym_start(
    storage: &Storage,
    now: &Now,
    request: GymStartRequest,
) -> Result<ActiveSession, CoreError> {
    let is_guided = match request.session_type {
        None => false,
        Some(SessionType::GuidedWorkout) => true,
        // It is written down afterwards.
        Some(SessionType::QuickLog) => return invalid("sessionType", "invalid"),
    };
    let mut tx = storage.writer().begin().await?;
    let planned = planned_title(&mut tx, now, request.occurrence.as_ref()).await?;
    let title = match request.routine_id {
        Some(routine) => Some(gym::routine_name(&mut tx, routine).await?),
        None => planned.or(request.title.map(|title| name(&title, MAX_TITLE_CHARS, "title")).transpose()?),
    };
    let new = New {
        source: DataSource::Gym,
        activity_type: ActivityType::Gym,
        title: title.as_deref(),
        occurrence: request.occurrence.as_ref(),
        utc_offset_minutes: request.utc_offset_minutes,
    };
    let id = begin(&mut tx, now, new).await?;
    match (&request.exercises, request.routine_id) {
        (Some(exercises), _) => gym::add_exercises(&mut tx, id, exercises).await?,
        (None, Some(routine)) => gym::copy_routine(&mut tx, routine, id).await?,
        (None, None) => {}
    }
    if let Some(routine) = request.routine_id {
        coach::workout_started(&mut tx, id, routine).await?;
    }
    if let Some(kind) = &request.session_type {
        sqlx::query("UPDATE activity_sessions SET session_type = ?2 WHERE id = ?1")
            .bind(id.to_string())
            .bind(choice(kind)?)
            .execute(&mut *tx)
            .await?;
    }
    let open = expect(&mut tx, now, id).await?;
    let session = view(&mut tx, now, open).await?;
    // There would be nothing to show.
    if is_guided && session.gym.as_ref().is_none_or(|gym| gym.exercises.is_empty()) {
        return invalid("exercises", "required");
    }
    tx.commit().await?;
    Ok(session)
}

async fn set_running(
    storage: &Storage,
    now: &Now,
    id: Uuid,
    running: bool,
) -> Result<ActiveSession, CoreError> {
    let mut tx = storage.writer().begin().await?;
    let mut open = expect(&mut tx, now, id).await?;
    open.watch.set_running(running, now.reading());
    // A countdown would call the person back from a pause.
    if !running && gym::session_type(&mut tx, id).await? == Some(SessionType::GuidedWorkout) {
        gym::set_rest(&mut tx, now, id, 0).await?;
    }
    save_watch(&mut tx, id, &open.watch, now).await?;
    let session = view(&mut tx, now, open).await?;
    tx.commit().await?;
    Ok(session)
}

pub async fn session_pause(
    storage: &Storage,
    now: &Now,
    request: SessionRequest,
) -> Result<ActiveSession, CoreError> {
    set_running(storage, now, request.session_id, false).await
}

pub async fn session_resume(
    storage: &Storage,
    now: &Now,
    request: SessionRequest,
) -> Result<ActiveSession, CoreError> {
    set_running(storage, now, request.session_id, true).await
}

pub async fn session_finish(
    storage: &Storage,
    now: &Now,
    request: SessionFinishRequest,
) -> Result<ActivityDetail, CoreError> {
    let id = request.session_id;
    let mut tx = storage.writer().begin().await?;
    let Some(open) = load(&mut tx, now).await?.filter(|open| open.id == id) else {
        // Finished already, and only the answer was lost.
        return detail(&mut tx, now, id).await;
    };
    if open.source == DataSource::Gym && request.distance_m.is_some() {
        return invalid("distanceM", "invalid");
    }
    let done = open.watch.finish(request.active_ms, now.reading())?;
    let activity = Activity::new(
        id,
        NewActivity {
            activity_type: open.activity_type,
            source: open.source,
            title: request.title,
            started_at_ms: open.started_at_ms,
            ended_at_ms: open.started_at_ms.saturating_add(done.elapsed_ms),
            utc_offset_minutes: open.utc_offset_minutes,
            active_ms: done.active_ms,
            distance_m: request.distance_m,
            avg_heart_rate_bpm: None,
            notes: request.notes,
        },
    )?;
    complete_activity(&mut tx, &activity, now.wall_ms).await?;
    sqlx::query("DELETE FROM open_timers WHERE session_id = ?1")
        .bind(id.to_string())
        .execute(&mut *tx)
        .await?;
    gym::drop_empty(&mut tx, id).await?;
    coach::workout_finished(&mut tx, id).await?;
    resolve(&mut tx, activity.id).await?;
    let detail = detail(&mut tx, now, id).await?;
    tx.commit().await?;
    Ok(detail)
}

pub async fn session_discard(storage: &Storage, now: &Now, request: SessionRequest) -> Result<(), CoreError> {
    let mut tx = storage.writer().begin().await?;
    let open = expect(&mut tx, now, request.session_id).await?;
    sqlx::query("DELETE FROM activity_sessions WHERE id = ?1")
        .bind(open.id.to_string())
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}
