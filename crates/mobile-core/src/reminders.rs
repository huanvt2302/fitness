//! Calculates the complete list of alarms. Android replaces its old list with it.

use fitness_contracts::{
    OccurrenceAction, OccurrenceChangeRequest, OccurrenceRef, OccurrenceStatus, ReminderSettings,
};
use fitness_domain::schedule::{QuietHours, resolve};
use jiff::SignedDuration;
use sqlx::SqliteConnection;

use crate::{
    CoreError, Now, Storage,
    plans::{Board, change_occurrence, has_ended},
    text::{clock, id, invalid, stored_time, time},
};

const DAYS_AHEAD: u32 = 14;
/// Android can still be waiting to deliver a recent reminder, or the phone was restarting. The list includes
/// these, and Android shows the ones it has not shown yet.
const LOOK_BACK: SignedDuration = SignedDuration::from_mins(60);
const SNOOZE_MS: i64 = 15 * 60_000;
/// The buttons of a shown reminder work this long.
const SHOWN_MS: i64 = 7 * 24 * 60 * 60_000;
/// Each needs two alarms, and Android refuses more than 500 for one app.
const MAX_ALARMS: i64 = 100;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Alarm {
    /// Stays the same for the same workout and day, so replacing cannot create a second alarm.
    pub alarm_id: i64,
    pub fire_at_ms: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Alarms {
    pub alarms: Vec<Alarm>,
    /// Ask again every day, because a plan can begin after the days that are calculated now.
    pub refresh_daily: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown {
    pub title: String,
    pub local_time: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReminderAnswer {
    Snooze,
    Skip,
    Done,
}

/// No more reminders for it.
fn is_settled(status: OccurrenceStatus) -> bool {
    !matches!(status, OccurrenceStatus::Planned | OccurrenceStatus::Past)
}

/// The first alarms can be in the past by up to one hour. Call after a plan change, a restart, an app update, or a
/// change of the time or time zone.
pub async fn rebuild(storage: &Storage, now: &Now) -> Result<Alarms, CoreError> {
    let mut tx = storage.writer().begin().await?;
    let alarms = calculate(&mut tx, now).await?;
    tx.commit().await?;
    Ok(alarms)
}

async fn calculate(tx: &mut SqliteConnection, now: &Now) -> Result<Alarms, CoreError> {
    let settings = read_settings(tx).await?;
    if !settings.enabled {
        sqlx::query("DELETE FROM scheduled_notifications WHERE state <> 'SHOWN'").execute(tx).await?;
        return Ok(Alarms::default());
    }
    let quiet = quiet_hours(&settings)?;
    let after = now.timestamp() - LOOK_BACK;
    let board = Board::load(tx, now).await?;
    sqlx::query("DELETE FROM scheduled_notifications WHERE state = 'SHOWN' AND fire_at_ms < ?1")
        .bind(now.wall_ms - SHOWN_MS)
        .execute(&mut *tx)
        .await?;
    sqlx::query("UPDATE scheduled_notifications SET fire_at_ms = -1 WHERE state = 'SCHEDULED'")
        .execute(&mut *tx)
        .await?;
    let snoozed: Vec<(i64, String, String, i64)> = sqlx::query_as(
        "SELECT alarm_id, schedule_id, occurrence_date, fire_at_ms FROM scheduled_notifications
         WHERE state = 'SNOOZED'",
    )
    .fetch_all(&mut *tx)
    .await?;
    for (alarm_id, plan, original, fire_at_ms) in snoozed {
        let reference = OccurrenceRef { schedule_id: id(&plan)?, original_date: original };
        let waits = board.find(&reference).is_ok_and(|(plan, at)| !is_settled(board.status(plan, &at)));
        if !waits || fire_at_ms <= after.as_millisecond() {
            sqlx::query("DELETE FROM scheduled_notifications WHERE alarm_id = ?1")
                .bind(alarm_id)
                .execute(&mut *tx)
                .await?;
        }
    }
    for plan in &board.plans {
        for reminder in plan.schedule.reminders(&now.zone, after, DAYS_AHEAD, quiet) {
            let Some(at) = plan.schedule.occurrence(reminder.original_date) else { continue };
            if is_settled(board.status(plan, &at)) {
                continue;
            }
            // A shown one is announced again only for a later time.
            sqlx::query(
                "INSERT INTO scheduled_notifications (schedule_id, occurrence_date, fire_at_ms, state)
                 VALUES (?1, ?2, ?3, 'SCHEDULED')
                 ON CONFLICT (schedule_id, occurrence_date)
                 DO UPDATE SET fire_at_ms = excluded.fire_at_ms, state = 'SCHEDULED'
                 WHERE state = 'SCHEDULED' OR state = 'SHOWN' AND excluded.fire_at_ms > ?4",
            )
            .bind(plan.id.to_string())
            .bind(reminder.original_date.to_string())
            .bind(reminder.fire_at.as_millisecond())
            .bind(now.wall_ms)
            .execute(&mut *tx)
            .await?;
        }
    }
    sqlx::query("DELETE FROM scheduled_notifications WHERE fire_at_ms = -1").execute(&mut *tx).await?;
    let alarms: Vec<(i64, i64)> = sqlx::query_as(
        "SELECT alarm_id, fire_at_ms FROM scheduled_notifications
         WHERE state <> 'SHOWN' AND fire_at_ms > ?1 ORDER BY fire_at_ms, alarm_id LIMIT ?2",
    )
    .bind(after.as_millisecond())
    .bind(MAX_ALARMS)
    .fetch_all(tx)
    .await?;
    let refresh_daily = board.plans.iter().any(|plan| {
        plan.schedule.reminder_minutes_before.is_some() && !has_ended(&plan.schedule, board.today)
    });
    let alarms = alarms.into_iter().map(|(alarm_id, fire_at_ms)| Alarm { alarm_id, fire_at_ms }).collect();
    Ok(Alarms { alarms, refresh_daily })
}

struct Row {
    occurrence: OccurrenceRef,
    is_snoozed: bool,
}

async fn find(tx: &mut SqliteConnection, alarm_id: i64) -> Result<Option<Row>, CoreError> {
    let row: Option<(String, String, bool)> = sqlx::query_as(
        "SELECT schedule_id, occurrence_date, state = 'SNOOZED' FROM scheduled_notifications
         WHERE alarm_id = ?1",
    )
    .bind(alarm_id)
    .fetch_optional(tx)
    .await?;
    row.map(|(plan, original_date, is_snoozed)| {
        let occurrence = OccurrenceRef { schedule_id: id(&plan)?, original_date };
        Ok(Row { occurrence, is_snoozed })
    })
    .transpose()
}

/// What a due reminder says, or `None` when nothing should be shown any more.
pub async fn show(storage: &Storage, now: &Now, alarm_id: i64) -> Result<Option<Shown>, CoreError> {
    let mut tx = storage.writer().begin().await?;
    if !read_settings(&mut tx).await?.enabled {
        return Ok(None);
    }
    let Some(row) = find(&mut tx, alarm_id).await? else { return Ok(None) };
    let board = Board::load(&mut tx, now).await?;
    let (plan, at) = match board.find(&row.occurrence) {
        Err(CoreError::NotFound) => return Ok(None),
        found => found?,
    };
    let status = board.status(plan, &at);
    let has_just_begun = || {
        resolve(&now.zone, at.date, at.time)
            .is_some_and(|start| now.timestamp().duration_since(start) < LOOK_BACK)
    };
    let is_late = status == OccurrenceStatus::Past && !row.is_snoozed && !has_just_begun();
    if is_settled(status) || is_late {
        return Ok(None);
    }
    let shown = Shown { title: plan.title.clone(), local_time: clock(at.time) };
    sqlx::query("UPDATE scheduled_notifications SET state = 'SHOWN', fire_at_ms = ?2 WHERE alarm_id = ?1")
        .bind(alarm_id)
        .bind(now.wall_ms)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Some(shown))
}

/// A button of the reminder. Answers with the new list of alarms.
pub async fn answer(
    storage: &Storage,
    now: &Now,
    alarm_id: i64,
    answer: ReminderAnswer,
) -> Result<Alarms, CoreError> {
    let mut tx = storage.writer().begin().await?;
    let row = find(&mut tx, alarm_id).await?.ok_or(CoreError::NotFound)?;
    let board = Board::load(&mut tx, now).await?;
    let (plan, at) = board.find(&row.occurrence)?;
    let is_done = matches!(board.status(plan, &at), OccurrenceStatus::Done | OccurrenceStatus::InProgress);
    let action = match answer {
        ReminderAnswer::Snooze => None,
        ReminderAnswer::Skip => Some(OccurrenceAction::Skip),
        ReminderAnswer::Done => Some(OccurrenceAction::Done),
    };
    match action {
        None => {
            sqlx::query(
                "UPDATE scheduled_notifications SET state = 'SNOOZED', fire_at_ms = ?2 WHERE alarm_id = ?1",
            )
            .bind(alarm_id)
            .bind(now.wall_ms + SNOOZE_MS)
            .execute(&mut *tx)
            .await?;
        }
        Some(_) if is_done => {}
        Some(action) => {
            let (new_date, new_time) = (None, None);
            let change = OccurrenceChangeRequest { occurrence: row.occurrence, action, new_date, new_time };
            change_occurrence(&mut tx, now, change).await?;
        }
    }
    let alarms = calculate(&mut tx, now).await?;
    tx.commit().await?;
    Ok(alarms)
}

async fn read_settings(connection: &mut SqliteConnection) -> Result<ReminderSettings, CoreError> {
    let row: Option<(bool, Option<String>, Option<String>)> =
        sqlx::query_as("SELECT enabled, quiet_from, quiet_until FROM reminder_settings")
            .fetch_optional(connection)
            .await?;
    let (enabled, quiet_from, quiet_until) = row.unwrap_or((true, None, None));
    Ok(ReminderSettings { enabled, quiet_from, quiet_until })
}

fn quiet_hours(settings: &ReminderSettings) -> Result<Option<QuietHours>, CoreError> {
    let (Some(from), Some(until)) = (&settings.quiet_from, &settings.quiet_until) else { return Ok(None) };
    Ok(Some(QuietHours { from: stored_time(from)?, until: stored_time(until)? }))
}

/// The settings, and the time of the next reminder in milliseconds.
pub async fn settings(storage: &Storage, now: &Now) -> Result<(ReminderSettings, Option<i64>), CoreError> {
    let mut connection = storage.reader().acquire().await?;
    let settings = read_settings(&mut connection).await?;
    let next = sqlx::query_scalar(
        "SELECT MIN(fire_at_ms) FROM scheduled_notifications WHERE state <> 'SHOWN' AND fire_at_ms > ?1",
    )
    .bind(now.wall_ms)
    .fetch_one(&mut *connection)
    .await?;
    Ok((settings, next))
}

pub async fn reminder_update(
    storage: &Storage,
    _now: &Now,
    request: ReminderSettings,
) -> Result<(), CoreError> {
    let times = [&request.quiet_from, &request.quiet_until]
        .map(|text| text.as_deref().map(|text| time(text, "quietHours")).transpose());
    match times {
        [Ok(None), Ok(None)] => {}
        [Ok(Some(from)), Ok(Some(until))] if from != until => {}
        _ => return invalid("quietHours", "invalid"),
    }
    sqlx::query(
        "INSERT OR REPLACE INTO reminder_settings (id, enabled, quiet_from, quiet_until) VALUES (1, ?1, ?2, ?3)",
    )
    .bind(request.enabled)
    .bind(request.quiet_from)
    .bind(request.quiet_until)
    .execute(storage.writer())
    .await?;
    Ok(())
}
