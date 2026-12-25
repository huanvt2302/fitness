//! Calculates the complete list of alarms. Android replaces its old list with it.

use fitness_domain::schedule::{Exception, ExceptionAction, QuietHours, Schedule};
use jiff::{
    SignedDuration, Timestamp,
    civil::{Date, Time},
    tz::TimeZone,
};
use uuid::Uuid;

use crate::{CoreError, Storage};

const DAYS_AHEAD: u32 = 14;
/// Android can still be waiting to deliver a recent reminder, or the phone was restarting. The list includes
/// these, and Android shows the ones it has not shown yet.
const LOOK_BACK: SignedDuration = SignedDuration::from_mins(60);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Alarm {
    /// Stays the same for the same workout and day, so replacing cannot create a second alarm.
    pub alarm_id: i64,
    pub fire_at_ms: i64,
}

pub async fn save_schedule(
    storage: &Storage,
    id: Uuid,
    title: &str,
    schedule: &Schedule,
    now_ms: i64,
) -> Result<(), CoreError> {
    let mut tx = storage.writer().begin().await?;
    sqlx::query(
        "INSERT INTO workout_schedules (id, title, activity_type, start_date, end_date, local_time,
           weekday_mask, reminder_minutes_before, is_rest_day, created_at_ms, updated_at_ms)
         VALUES (?1, ?2, 'OTHER', ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?9)
         ON CONFLICT (id) DO UPDATE SET title = excluded.title, start_date = excluded.start_date,
           end_date = excluded.end_date, local_time = excluded.local_time,
           weekday_mask = excluded.weekday_mask, reminder_minutes_before = excluded.reminder_minutes_before,
           is_rest_day = excluded.is_rest_day, updated_at_ms = excluded.updated_at_ms",
    )
    .bind(id.to_string())
    .bind(title)
    .bind(schedule.start_date.to_string())
    .bind(schedule.end_date.map(|d| d.to_string()))
    .bind(schedule.local_time.strftime("%H:%M").to_string())
    .bind(schedule.weekday_mask)
    .bind(schedule.reminder_minutes_before)
    .bind(schedule.is_rest_day)
    .bind(now_ms)
    .execute(&mut *tx)
    .await?;
    sqlx::query("DELETE FROM schedule_exceptions WHERE schedule_id = ?1")
        .bind(id.to_string())
        .execute(&mut *tx)
        .await?;
    for exception in &schedule.exceptions {
        let (action, date, time) = match &exception.action {
            ExceptionAction::Skip => ("SKIP", None, None),
            ExceptionAction::Move { date, time } => {
                ("MOVE", Some(date.to_string()), time.map(|t| t.strftime("%H:%M").to_string()))
            }
        };
        sqlx::query("INSERT INTO schedule_exceptions VALUES (?1, ?2, ?3, ?4, ?5)")
            .bind(id.to_string())
            .bind(exception.original_date.to_string())
            .bind(action)
            .bind(date)
            .bind(time)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(())
}

pub async fn cancel_schedule(storage: &Storage, id: Uuid, now_ms: i64) -> Result<(), CoreError> {
    sqlx::query("UPDATE workout_schedules SET cancelled_at_ms = ?2, updated_at_ms = ?2 WHERE id = ?1")
        .bind(id.to_string())
        .bind(now_ms)
        .execute(storage.writer())
        .await?;
    Ok(())
}

/// The first alarms can be in the past by up to one hour. Call after a plan change, restart, app update, or a change of time or time zone.
pub async fn rebuild(
    storage: &Storage,
    zone: &TimeZone,
    now_ms: i64,
    quiet: Option<QuietHours>,
) -> Result<Vec<Alarm>, CoreError> {
    let now = Timestamp::from_millisecond(now_ms).map_err(|_| CoreError::Corrupt("time"))?;
    let after = now - LOOK_BACK;
    let mut tx = storage.writer().begin().await?;
    sqlx::query("UPDATE scheduled_notifications SET fire_at_ms = -1 WHERE state = 'SCHEDULED'")
        .execute(&mut *tx)
        .await?;
    let rows: Vec<ScheduleRow> = sqlx::query_as(
        "SELECT id, start_date, end_date, local_time, weekday_mask, reminder_minutes_before, is_rest_day
         FROM workout_schedules WHERE cancelled_at_ms IS NULL",
    )
    .fetch_all(&mut *tx)
    .await?;
    for row in rows {
        let exceptions: Vec<(String, String, Option<String>, Option<String>)> = sqlx::query_as(
            "SELECT original_date, action, new_date, new_local_time FROM schedule_exceptions
             WHERE schedule_id = ?1",
        )
        .bind(&row.id)
        .fetch_all(&mut *tx)
        .await?;
        let id = row.id.clone();
        let schedule = row.into_schedule(exceptions)?;
        for reminder in schedule.reminders(zone, after, DAYS_AHEAD, quiet) {
            sqlx::query(
                "INSERT INTO scheduled_notifications (schedule_id, occurrence_date, fire_at_ms, state)
                 VALUES (?1, ?2, ?3, 'SCHEDULED')
                 ON CONFLICT (schedule_id, occurrence_date)
                 DO UPDATE SET fire_at_ms = excluded.fire_at_ms, state = 'SCHEDULED'",
            )
            .bind(&id)
            .bind(reminder.original_date.to_string())
            .bind(reminder.fire_at.as_millisecond())
            .execute(&mut *tx)
            .await?;
        }
    }
    sqlx::query("DELETE FROM scheduled_notifications WHERE fire_at_ms = -1").execute(&mut *tx).await?;
    let alarms: Vec<(i64, i64)> = sqlx::query_as(
        "SELECT alarm_id, fire_at_ms FROM scheduled_notifications WHERE fire_at_ms > ?1 ORDER BY fire_at_ms",
    )
    .bind(after.as_millisecond())
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(alarms.into_iter().map(|(alarm_id, fire_at_ms)| Alarm { alarm_id, fire_at_ms }).collect())
}

#[derive(sqlx::FromRow)]
struct ScheduleRow {
    id: String,
    start_date: String,
    end_date: Option<String>,
    local_time: String,
    weekday_mask: u8,
    reminder_minutes_before: Option<u32>,
    is_rest_day: bool,
}

impl ScheduleRow {
    fn into_schedule(
        self,
        exceptions: Vec<(String, String, Option<String>, Option<String>)>,
    ) -> Result<Schedule, CoreError> {
        Ok(Schedule {
            start_date: date(&self.start_date)?,
            end_date: self.end_date.as_deref().map(date).transpose()?,
            local_time: time(&self.local_time)?,
            weekday_mask: self.weekday_mask,
            is_rest_day: self.is_rest_day,
            reminder_minutes_before: self.reminder_minutes_before,
            exceptions: exceptions
                .into_iter()
                .map(|(original, action, new_date, new_time)| {
                    Ok(Exception {
                        original_date: date(&original)?,
                        action: if action == "SKIP" {
                            ExceptionAction::Skip
                        } else {
                            ExceptionAction::Move {
                                date: date(new_date.as_deref().ok_or(CoreError::Corrupt("moved date"))?)?,
                                time: new_time.as_deref().map(time).transpose()?,
                            }
                        },
                    })
                })
                .collect::<Result<_, CoreError>>()?,
        })
    }
}

fn date(text: &str) -> Result<Date, CoreError> {
    text.parse().map_err(|_| CoreError::Corrupt("date"))
}

fn time(text: &str) -> Result<Time, CoreError> {
    text.parse().map_err(|_| CoreError::Corrupt("time"))
}
