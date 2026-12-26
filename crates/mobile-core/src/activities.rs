//! Finished activities: entering, reading, changing and deleting them.

use fitness_contracts::{
    ActivityDetail, ActivityDto, ActivityRequest, CreateActivityRequest, EditScope, SessionType, SourceKind,
    UpdateActivityRequest,
};
use fitness_domain::{
    Activity, ActivityType, DataSource, NewActivity,
    activity::{MAX_NOTES_CHARS, MAX_TITLE_CHARS, check_entry},
    fitness::average_pace_s_per_km,
};
use sqlx::SqliteConnection;
use uuid::Uuid;

use crate::{
    CoreError, Now, Storage, gym,
    overlap::{delete_session, resolve},
    plans,
    quick_log::quick_log,
    storage::{complete_activity, find_activity, insert_activity},
    text::name,
    workouts::occurrence,
};

fn scope(activity: &ActivityDto) -> EditScope {
    match activity.source {
        _ if activity.session_type == Some(SessionType::QuickLog) => EditScope::QuickLog,
        SourceKind::Manual | SourceKind::Timer => EditScope::All,
        SourceKind::Gym => EditScope::Gym,
        SourceKind::Gps => EditScope::Words,
        // An import replaces the title.
        SourceKind::HealthConnect => EditScope::Notes,
    }
}

pub(crate) async fn detail(
    connection: &mut SqliteConnection,
    now: &Now,
    id: Uuid,
) -> Result<ActivityDetail, CoreError> {
    let activity = find_activity(connection, id).await?;
    let (plan, original): (Option<String>, Option<String>) =
        sqlx::query_as("SELECT schedule_id, occurrence_date FROM activity_sessions WHERE id = ?1")
            .bind(id.to_string())
            .fetch_one(&mut *connection)
            .await?;
    let is_gym = activity.source == SourceKind::Gym;
    let gym = if is_gym { Some(gym::workout(connection, now, id).await?) } else { None };
    // As while the run was recorded: the time without a signal says nothing about the pace.
    let no_signal: i64 =
        sqlx::query_scalar("SELECT no_signal_ms FROM running_sessions WHERE session_id = ?1")
            .bind(id.to_string())
            .fetch_optional(&mut *connection)
            .await?
            .unwrap_or(0);
    let measured = activity.active_ms.saturating_sub(no_signal).max(0).unsigned_abs();
    let has_pace = matches!(
        ActivityType::from(activity.activity_type),
        ActivityType::Running | ActivityType::Walking | ActivityType::Cycling
    );
    let distance = activity.distance_m.filter(|_| has_pace);
    Ok(ActivityDetail {
        edit: scope(&activity),
        can_delete: true,
        pace_s_per_km: distance.and_then(|m| average_pace_s_per_km(measured, m)),
        occurrence: occurrence(plan.as_deref(), original)?,
        gym,
        quick_log: quick_log(connection, id).await?,
        activity,
    })
}

pub async fn activity_get(
    storage: &Storage,
    now: &Now,
    request: ActivityRequest,
) -> Result<ActivityDetail, CoreError> {
    detail(&mut *storage.reader().acquire().await?, now, request.id).await
}

pub async fn activity_create(
    storage: &Storage,
    now: &Now,
    request: CreateActivityRequest,
) -> Result<ActivityDto, CoreError> {
    let data = NewActivity {
        activity_type: request.activity_type.into(),
        source: DataSource::Manual,
        title: request.title,
        started_at_ms: request.started_at_ms,
        ended_at_ms: request.ended_at_ms,
        utc_offset_minutes: request.utc_offset_minutes,
        active_ms: request.active_ms,
        distance_m: request.distance_m,
        avg_heart_rate_bpm: None,
        notes: request.notes,
    };
    let activity = Activity::new(Uuid::now_v7(), data)?;
    check_entry(&activity.data, now.wall_ms)?;
    let mut tx = storage.writer().begin().await?;
    insert_activity(&mut tx, &activity, now.wall_ms).await?;
    if let Some(at) = &request.occurrence {
        plans::link(&mut tx, now, at).await?;
        sqlx::query("UPDATE activity_sessions SET schedule_id = ?2, occurrence_date = ?3 WHERE id = ?1")
            .bind(activity.id.to_string())
            .bind(at.schedule_id.to_string())
            .bind(&at.original_date)
            .execute(&mut *tx)
            .await?;
    }
    resolve(&mut tx, activity.id).await?;
    let answer = find_activity(&mut tx, activity.id).await?;
    tx.commit().await?;
    Ok(answer)
}

pub async fn activity_update(
    storage: &Storage,
    now: &Now,
    request: UpdateActivityRequest,
) -> Result<ActivityDetail, CoreError> {
    let id = request.id;
    let mut tx = storage.writer().begin().await?;
    let old = find_activity(&mut tx, id).await?;
    let scope = scope(&old);
    let same_kind = (request.activity_type, request.distance_m) == (old.activity_type, old.distance_m);
    let same_time = (request.started_at_ms, request.utc_offset_minutes, request.active_ms)
        == (old.started_at_ms, old.utc_offset_minutes, old.active_ms);
    let same_title = request.title == old.title;
    let is_allowed = match scope {
        EditScope::All => true,
        EditScope::Gym => same_kind,
        EditScope::Words => same_kind && same_time,
        EditScope::Notes => same_kind && same_time && same_title,
        // Has a command of its own.
        EditScope::QuickLog => false,
    };
    if !is_allowed {
        return Err(CoreError::ConflictIn("source", "locked"));
    }
    if matches!(scope, EditScope::Words | EditScope::Notes) {
        // A run with a long pause may be older than the limits for an entry.
        let words = [(request.title, MAX_TITLE_CHARS, "title"), (request.notes, MAX_NOTES_CHARS, "notes")];
        let [title, notes] = words.map(|(text, max, field)| {
            let text = text.filter(|text| !text.trim().is_empty());
            text.map(|text| name(&text, max, field)).transpose()
        });
        sqlx::query("UPDATE activity_sessions SET title = ?2, notes = ?3, updated_at_ms = ?4 WHERE id = ?1")
            .bind(id.to_string())
            .bind(title?)
            .bind(notes?)
            .bind(now.wall_ms)
            .execute(&mut *tx)
            .await?;
    } else {
        let pauses = (old.ended_at_ms - old.started_at_ms - old.active_ms).max(0);
        let data = NewActivity {
            activity_type: request.activity_type.into(),
            source: match old.source {
                SourceKind::Manual => DataSource::Manual,
                SourceKind::Gym => DataSource::Gym,
                _ => DataSource::Timer,
            },
            title: request.title,
            started_at_ms: request.started_at_ms,
            ended_at_ms: request.started_at_ms.saturating_add(request.active_ms).saturating_add(pauses),
            utc_offset_minutes: request.utc_offset_minutes,
            active_ms: request.active_ms,
            distance_m: request.distance_m,
            avg_heart_rate_bpm: old.avg_heart_rate_bpm,
            notes: request.notes,
        };
        let activity = Activity::new(id, data)?;
        // A measured workout can be shorter than one that is entered.
        if !same_time {
            check_entry(&activity.data, now.wall_ms)?;
        }
        complete_activity(&mut tx, &activity, now.wall_ms).await?;
        resolve(&mut tx, activity.id).await?;
    }
    let detail = detail(&mut tx, now, id).await?;
    tx.commit().await?;
    Ok(detail)
}

pub async fn activity_delete(
    storage: &Storage,
    _now: &Now,
    request: ActivityRequest,
) -> Result<(), CoreError> {
    let mut tx = storage.writer().begin().await?;
    find_activity(&mut tx, request.id).await?;
    delete_session(&mut tx, request.id).await?;
    tx.commit().await?;
    storage.empty_journal().await;
    Ok(())
}
