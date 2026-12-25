//! What the widget on the home screen may show (F17). Everybody near the phone can read it, so nothing is shown that
//! the person did not turn on.

use fitness_contracts::{GoalKind, OccurrenceStatus, WidgetSettings};
use fitness_domain::progress::weeks;
use jiff::ToSpan;
use serde::Serialize;

use crate::{
    CoreError, Now, Storage,
    plans::Board,
    progress::{counted, sum},
    text::{choice, clock},
};

const DAYS_AHEAD: usize = 7;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WidgetView {
    pub week: Option<WidgetWeek>,
    pub plan: Option<WidgetPlan>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WidgetWeek {
    pub workouts: u32,
    pub minutes: i64,
    /// Workouts for each week, unless the goal is paused.
    pub goal: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WidgetPlan {
    pub next: Option<WidgetWorkout>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WidgetWorkout {
    pub title: String,
    pub date: String,
    pub local_time: String,
}

/// Off until the person decides otherwise.
pub async fn settings(storage: &Storage) -> Result<WidgetSettings, CoreError> {
    let row: Option<(bool, bool)> = sqlx::query_as("SELECT show_week, show_plan FROM widget_settings")
        .fetch_optional(storage.reader())
        .await?;
    let (show_week, show_plan) = row.unwrap_or_default();
    Ok(WidgetSettings { show_week, show_plan })
}

pub async fn update(storage: &Storage, settings: &WidgetSettings) -> Result<(), CoreError> {
    sqlx::query("INSERT OR REPLACE INTO widget_settings (id, show_week, show_plan) VALUES (1, ?1, ?2)")
        .bind(settings.show_week)
        .bind(settings.show_plan)
        .execute(storage.writer())
        .await?;
    Ok(())
}

/// `None` when nothing is turned on.
pub async fn view(storage: &Storage, now: &Now) -> Result<Option<WidgetView>, CoreError> {
    let settings = settings(storage).await?;
    if !settings.show_week && !settings.show_plan {
        return Ok(None);
    }
    Ok(Some(WidgetView {
        week: if settings.show_week { Some(week(storage, now).await?) } else { None },
        plan: if settings.show_plan { Some(WidgetPlan { next: next(storage, now).await? }) } else { None },
    }))
}

async fn week(storage: &Storage, now: &Now) -> Result<WidgetWeek, CoreError> {
    let today = now.today();
    let (from, to) = weeks(today, 1).last().copied().unwrap_or((today, today));
    let mut connection = storage.reader().acquire().await?;
    let sum = sum(&counted(&mut connection, from, to).await?);
    let goal = sqlx::query_scalar(
        "SELECT target FROM fitness_goals WHERE kind = ?1 AND effective_to IS NULL AND paused = 0",
    )
    .bind(choice(&GoalKind::WeeklyWorkouts)?)
    .fetch_optional(&mut *connection)
    .await?;
    Ok(WidgetWeek { workouts: sum.workouts, minutes: sum.active_ms / 60_000, goal })
}

async fn next(storage: &Storage, now: &Now) -> Result<Option<WidgetWorkout>, CoreError> {
    let board = Board::load(&mut *storage.reader().acquire().await?, now).await?;
    let time = clock(now.zone.to_datetime(now.timestamp()).time());
    for day in board.today.series(1.day()).take(DAYS_AHEAD + 1) {
        let is_today = day == board.today;
        let mut workouts = board.day(day).workouts.into_iter();
        let next =
            workouts.find(|w| w.status == OccurrenceStatus::Planned && (!is_today || w.local_time >= time));
        if let Some(next) = next {
            let (title, date, local_time) = (next.title, next.date, next.local_time);
            return Ok(Some(WidgetWorkout { title, date, local_time }));
        }
    }
    Ok(None)
}
