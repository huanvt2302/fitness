//! The workout plan. The rules for one plan are in `fitness_domain::schedule`.
//!
//! A date with a record or a done mark is kept: it stays in its plan whatever happens to the plan. So nothing here
//! can remove a workout that is done or in progress.

use std::collections::{HashMap, HashSet};

use fitness_contracts::{
    ActivityKind, OccurrenceAction, OccurrenceChangeRequest, OccurrenceRef, OccurrenceStatus, Plan, PlanDay,
    PlanRequest, PlannedWorkout, Schedule as ScheduleAnswer, ScheduleRequest, ScheduleSaveRequest,
};
use fitness_domain::{
    ActivityType,
    schedule::{Exception, ExceptionAction, Occurrence, Schedule},
};
use jiff::{ToSpan, civil::Date};
use sqlx::SqliteConnection;
use uuid::Uuid;

use crate::{
    CoreError, Now, Storage,
    text::{clock, date, id, invalid, name, number, stored_date, stored_time, time},
};

const MAX_PLANS: i64 = 50;
const MAX_DAYS: i64 = 42;
const MOVE_AHEAD_DAYS: i64 = 365;
const IS_DONE: CoreError = CoreError::ConflictIn("occurrence", "done");
const IS_PAST: CoreError = CoreError::ConflictIn("schedule", "past");

/// One row of `workout_schedules` with everything that belongs to it.
pub(crate) struct Planned {
    pub id: Uuid,
    pub title: String,
    activity_type: ActivityKind,
    pub routine_id: Option<Uuid>,
    planned_minutes: Option<u32>,
    pub schedule: Schedule,
    /// Records by original date, and whether they are still open.
    sessions: HashMap<Date, (Uuid, bool)>,
    done: HashSet<Date>,
}

impl Planned {
    fn answer(&self) -> ScheduleAnswer {
        let plan = &self.schedule;
        ScheduleAnswer {
            id: self.id,
            title: self.title.clone(),
            activity_type: self.activity_type,
            routine_id: self.routine_id,
            is_rest_day: plan.is_rest_day,
            start_date: plan.start_date.to_string(),
            end_date: plan.end_date.map(|d| d.to_string()),
            local_time: clock(plan.local_time),
            weekdays: (1..=7).filter(|day| plan.weekday_mask & (1 << (day - 1)) != 0).collect(),
            planned_minutes: self.planned_minutes,
            reminder_minutes_before: plan.reminder_minutes_before,
        }
    }

    fn has_exception(&self, date: Date) -> bool {
        self.schedule.exceptions.iter().any(|e| e.original_date == date)
    }
}

/// All plans at one moment.
pub(crate) struct Board {
    pub plans: Vec<Planned>,
    pub today: Date,
}

#[derive(sqlx::FromRow)]
struct Row {
    id: String,
    title: String,
    activity_type: String,
    routine_id: Option<String>,
    start_date: String,
    end_date: Option<String>,
    local_time: String,
    weekday_mask: u8,
    planned_minutes: Option<u32>,
    reminder_minutes_before: Option<u32>,
    is_rest_day: bool,
}

impl Board {
    pub async fn load(connection: &mut SqliteConnection, now: &Now) -> Result<Self, CoreError> {
        let rows: Vec<Row> = sqlx::query_as(
            "SELECT id, title, activity_type, routine_id, start_date, end_date, local_time, weekday_mask,
               planned_minutes, reminder_minutes_before, is_rest_day
             FROM workout_schedules WHERE cancelled_at_ms IS NULL ORDER BY created_at_ms, id",
        )
        .fetch_all(&mut *connection)
        .await?;
        let mut plans = Vec::with_capacity(rows.len());
        for row in rows {
            plans.push(Self::read(connection, row).await?);
        }
        Ok(Self { plans, today: now.today() })
    }

    async fn read(connection: &mut SqliteConnection, row: Row) -> Result<Planned, CoreError> {
        let exceptions: Vec<(String, String, Option<String>, Option<String>)> = sqlx::query_as(
            "SELECT original_date, action, new_date, new_local_time FROM schedule_exceptions
             WHERE schedule_id = ?1 ORDER BY original_date",
        )
        .bind(&row.id)
        .fetch_all(&mut *connection)
        .await?;
        let done: Vec<String> =
            sqlx::query_scalar("SELECT original_date FROM occurrences_done WHERE schedule_id = ?1")
                .bind(&row.id)
                .fetch_all(&mut *connection)
                .await?;
        let sessions: Vec<(String, String, bool)> = sqlx::query_as(
            "SELECT occurrence_date, id, status <> 'COMPLETED' FROM activity_sessions
             WHERE schedule_id = ?1 AND occurrence_date IS NOT NULL ORDER BY started_at_ms",
        )
        .bind(&row.id)
        .fetch_all(&mut *connection)
        .await?;
        let done: HashSet<Date> = done.iter().map(|d| stored_date(d)).collect::<Result<_, _>>()?;
        let sessions: HashMap<Date, (Uuid, bool)> = sessions
            .iter()
            .map(|(date, session, open)| Ok((stored_date(date)?, (id(session)?, *open))))
            .collect::<Result<_, CoreError>>()?;
        let exceptions = exceptions
            .into_iter()
            .map(|(original, action, to, at)| {
                let action = if action == "SKIP" {
                    ExceptionAction::Skip
                } else {
                    ExceptionAction::Move {
                        date: stored_date(to.as_deref().ok_or(CoreError::Corrupt("moved date"))?)?,
                        time: at.as_deref().map(stored_time).transpose()?,
                    }
                };
                Ok(Exception { original_date: stored_date(&original)?, action })
            })
            .collect::<Result<_, CoreError>>()?;
        let kept =
            sessions.keys().chain(done.iter().filter(|d| !sessions.contains_key(*d))).copied().collect();
        Ok(Planned {
            id: id(&row.id)?,
            title: row.title,
            activity_type: ActivityType::parse(&row.activity_type)
                .ok_or(CoreError::Corrupt("activity type"))?
                .into(),
            routine_id: row.routine_id.as_deref().map(id).transpose()?,
            planned_minutes: row.planned_minutes,
            schedule: Schedule {
                start_date: stored_date(&row.start_date)?,
                end_date: row.end_date.as_deref().map(stored_date).transpose()?,
                local_time: stored_time(&row.local_time)?,
                weekday_mask: row.weekday_mask,
                is_rest_day: row.is_rest_day,
                reminder_minutes_before: row.reminder_minutes_before,
                exceptions,
                kept,
            },
            sessions,
            done,
        })
    }

    pub fn plan(&self, id: Uuid) -> Result<&Planned, CoreError> {
        self.plans.iter().find(|plan| plan.id == id).ok_or(CoreError::NotFound)
    }

    pub fn find(&self, reference: &OccurrenceRef) -> Result<(&Planned, Occurrence), CoreError> {
        let plan = self.plan(reference.schedule_id)?;
        let original = date(&reference.original_date, "originalDate")?;
        Ok((plan, plan.schedule.occurrence(original).ok_or(CoreError::NotFound)?))
    }

    /// The rest plan of a day.
    fn rest_plan(&self, day: Date) -> Option<Uuid> {
        let mut rests = self.plans.iter().filter(|plan| plan.schedule.is_rest_day);
        rests.find(|p| p.schedule.occurrence(day).is_some_and(|o| !o.is_skipped)).map(|plan| plan.id)
    }

    pub fn status(&self, plan: &Planned, at: &Occurrence) -> OccurrenceStatus {
        match plan.sessions.get(&at.original_date) {
            Some((_, true)) => OccurrenceStatus::InProgress,
            Some((_, false)) => OccurrenceStatus::Done,
            None if plan.done.contains(&at.original_date) => OccurrenceStatus::Done,
            None if at.is_skipped => OccurrenceStatus::Skipped,
            // Someone who moves a workout to a rest day wants it there.
            None if !at.is_moved && self.rest_plan(at.date).is_some() => OccurrenceStatus::Rest,
            None if at.date < self.today => OccurrenceStatus::Past,
            None => OccurrenceStatus::Planned,
        }
    }

    pub fn day(&self, day: Date) -> PlanDay {
        let mut workouts: Vec<PlannedWorkout> = Vec::new();
        for plan in self.plans.iter().filter(|plan| !plan.schedule.is_rest_day) {
            for at in plan.schedule.occurrences(day, day) {
                let original_date = at.original_date.to_string();
                workouts.push(PlannedWorkout {
                    occurrence: OccurrenceRef { schedule_id: plan.id, original_date },
                    title: plan.title.clone(),
                    activity_type: plan.activity_type,
                    routine_id: plan.routine_id,
                    date: at.date.to_string(),
                    local_time: clock(at.time),
                    planned_minutes: plan.planned_minutes,
                    is_moved: at.is_moved,
                    status: self.status(plan, &at),
                    session_id: plan.sessions.get(&at.original_date).map(|(id, _)| *id),
                });
            }
        }
        workouts.sort_by(|a, b| (&a.local_time, &a.title).cmp(&(&b.local_time, &b.title)));
        PlanDay { date: day.to_string(), rest_schedule_id: self.rest_plan(day), workouts }
    }
}

pub async fn plan_get(storage: &Storage, now: &Now, request: PlanRequest) -> Result<Plan, CoreError> {
    let (from, to) = (date(&request.from_date, "fromDate")?, date(&request.to_date, "toDate")?);
    if to < from || to >= from.saturating_add(MAX_DAYS.days()) {
        return invalid("toDate", "outOfRange");
    }
    let board = Board::load(&mut *storage.reader().acquire().await?, now).await?;
    let days = from.series(1.day()).take_while(|day| *day <= to).map(|day| board.day(day)).collect();
    Ok(Plan { today: board.today.to_string(), days })
}

pub async fn schedule_get(
    storage: &Storage,
    now: &Now,
    request: ScheduleRequest,
) -> Result<ScheduleAnswer, CoreError> {
    let board = Board::load(&mut *storage.reader().acquire().await?, now).await?;
    let plan = board.plan(request.id)?;
    let mut answer = plan.answer();
    // A repeating plan that has begun can only change from today on.
    if plan.schedule.weekday_mask != 0 && plan.schedule.start_date < board.today {
        answer.start_date = board.today.to_string();
    }
    Ok(answer)
}

/// Checked values of a request.
struct Wanted {
    title: String,
    activity_type: ActivityKind,
    routine_id: Option<Uuid>,
    planned_minutes: Option<u32>,
    schedule: Schedule,
}

fn check(request: ScheduleSaveRequest) -> Result<Wanted, CoreError> {
    let is_rest_day = request.is_rest_day;
    let title = if is_rest_day { String::new() } else { name(&request.title, 100, "title")? };
    let mut weekday_mask = 0;
    for day in request.weekdays {
        if !(1..=7).contains(&day) {
            return invalid("weekdays", "invalid");
        }
        weekday_mask |= 1 << (day - 1);
    }
    let start_date = date(&request.start_date, "startDate")?;
    let end_date = request.end_date.as_deref().filter(|_| weekday_mask != 0);
    let end_date = end_date.map(|end| date(end, "endDate")).transpose()?;
    if end_date.is_some_and(|end| end < start_date) {
        return invalid("endDate", "outOfRange");
    }
    if let Some(minutes) = request.planned_minutes {
        number(minutes, 1..=1440, "plannedMinutes")?;
    }
    if let Some(minutes) = request.reminder_minutes_before {
        number(minutes, 0..=1440, "reminderMinutesBefore")?;
    }
    let is_gym = request.activity_type == ActivityKind::Gym && !is_rest_day;
    Ok(Wanted {
        title,
        activity_type: request.activity_type,
        routine_id: request.routine_id.filter(|_| is_gym),
        planned_minutes: request.planned_minutes.filter(|_| !is_rest_day),
        schedule: Schedule {
            start_date,
            end_date,
            local_time: time(&request.local_time, "localTime")?,
            weekday_mask,
            is_rest_day,
            reminder_minutes_before: request.reminder_minutes_before.filter(|_| !is_rest_day),
            exceptions: Vec::new(),
            kept: Vec::new(),
        },
    })
}

pub async fn schedule_save(
    storage: &Storage,
    now: &Now,
    request: ScheduleSaveRequest,
) -> Result<ScheduleAnswer, CoreError> {
    let mut tx = storage.writer().begin().await?;
    let answer = save_schedule(&mut tx, now, request).await?;
    tx.commit().await?;
    Ok(answer)
}

pub(crate) async fn save_schedule(
    tx: &mut SqliteConnection,
    now: &Now,
    request: ScheduleSaveRequest,
) -> Result<ScheduleAnswer, CoreError> {
    let (known, mut wanted) = (request.id, check(request)?);
    if let Some(routine) = wanted.routine_id {
        let found: Option<bool> =
            sqlx::query_scalar("SELECT true FROM gym_routines WHERE id = ?1 AND archived_at_ms IS NULL")
                .bind(routine.to_string())
                .fetch_optional(&mut *tx)
                .await?;
        found.ok_or(CoreError::NotFound)?;
    }
    let board = Board::load(tx, now).await?;
    let id = match known {
        None => {
            if wanted.schedule.start_date < board.today {
                return invalid("startDate", "outOfRange");
            }
            let open = board.plans.iter().filter(|plan| !has_ended(&plan.schedule, board.today)).count();
            if open as i64 >= MAX_PLANS {
                return invalid("schedule", "limit");
            }
            insert(tx, &wanted, now).await?
        }
        Some(id) => change(tx, board.plan(id)?, &mut wanted, board.today, now).await?,
    };
    Ok(Board::load(tx, now).await?.plan(id)?.answer())
}

/// Neither its days nor a moved workout reach today.
pub(crate) fn has_ended(plan: &Schedule, today: Date) -> bool {
    let last = if plan.weekday_mask == 0 { Some(plan.start_date) } else { plan.end_date };
    let moved_ahead = plan.exceptions.iter().any(|e| {
        plan.occurs_on(e.original_date)
            && matches!(e.action, ExceptionAction::Move { date, .. } if date >= today)
    });
    last.is_some_and(|last| last < today) && !moved_ahead
}

/// Changes a plan from today on. Answers with the ID of the plan that holds from then on.
async fn change(
    tx: &mut SqliteConnection,
    old: &Planned,
    wanted: &mut Wanted,
    today: Date,
    now: &Now,
) -> Result<Uuid, CoreError> {
    let yesterday = today.yesterday().map_err(|_| CoreError::Corrupt("date"))?;
    let (plan, new) = (&old.schedule, &wanted.schedule);
    let has_begun = plan.start_date < today;
    if has_begun && (plan.weekday_mask == 0 || plan.end_date.is_some_and(|end| end < yesterday)) {
        return Err(IS_PAST);
    }
    let same_kind = new.is_rest_day == plan.is_rest_day;
    if !has_begun {
        if new.start_date < today {
            return invalid("startDate", "outOfRange");
        }
        // A record cannot belong to a rest day.
        if same_kind || plan.kept.is_empty() {
            update(tx, old.id, wanted, now).await?;
            clean(tx, old, new, today).await?;
            return Ok(old.id);
        }
    } else {
        if new.end_date.is_some_and(|end| end < yesterday) {
            return invalid("endDate", "outOfRange");
        }
        let same = same_kind
            && new.start_date <= today
            && (new.weekday_mask, new.local_time) == (plan.weekday_mask, plan.local_time)
            && (&wanted.title, wanted.activity_type, wanted.routine_id)
                == (&old.title, old.activity_type, old.routine_id);
        if same {
            wanted.schedule.start_date = plan.start_date;
            update(tx, old.id, wanted, now).await?;
            clean(tx, old, &wanted.schedule, today).await?;
            return Ok(old.id);
        }
    }
    let start = new.start_date.max(today);
    if new.weekday_mask == 0 && new.start_date < today {
        return invalid("startDate", "outOfRange");
    }
    if new.end_date.is_some_and(|end| end < start) {
        return invalid("endDate", "outOfRange");
    }
    wanted.schedule.start_date = start;
    let id = insert(tx, wanted, now).await?;
    if same_kind {
        carry_over(tx, old, id, &wanted.schedule, today).await?;
    }
    end(tx, old, today, now).await?;
    Ok(id)
}

/// Gives dates from today on, with all that is known about them, to the plan that now has them.
async fn carry_over(
    tx: &mut SqliteConnection,
    old: &Planned,
    to: Uuid,
    new: &Schedule,
    today: Date,
) -> Result<(), CoreError> {
    let mut dates: HashSet<Date> = old.schedule.kept.iter().copied().collect();
    dates.extend(old.schedule.exceptions.iter().map(|e| e.original_date));
    dates.extend(reminded(tx, old.id).await?);
    for date in dates.into_iter().filter(|date| *date >= today && new.plans(*date)) {
        for sql in [
            "UPDATE schedule_exceptions SET schedule_id = ?1 WHERE schedule_id = ?2 AND original_date = ?3",
            "UPDATE occurrences_done SET schedule_id = ?1 WHERE schedule_id = ?2 AND original_date = ?3",
            "UPDATE activity_sessions SET schedule_id = ?1 WHERE schedule_id = ?2 AND occurrence_date = ?3",
            "UPDATE scheduled_notifications SET schedule_id = ?1 WHERE schedule_id = ?2 AND occurrence_date = ?3",
        ] {
            sqlx::query(sql)
                .bind(to.to_string())
                .bind(old.id.to_string())
                .bind(date.to_string())
                .execute(&mut *tx)
                .await?;
        }
    }
    Ok(())
}

/// The original dates that have a row for a reminder.
async fn reminded(tx: &mut SqliteConnection, plan: Uuid) -> Result<Vec<Date>, CoreError> {
    let dates: Vec<String> =
        sqlx::query_scalar("SELECT occurrence_date FROM scheduled_notifications WHERE schedule_id = ?1")
            .bind(plan.to_string())
            .fetch_all(tx)
            .await?;
    dates.iter().map(|date| stored_date(date)).collect()
}

/// Removes what is known about dates from today on that are not in the plan any more.
async fn clean(
    tx: &mut SqliteConnection,
    old: &Planned,
    new: &Schedule,
    today: Date,
) -> Result<(), CoreError> {
    let mut dates: HashSet<Date> = old.schedule.exceptions.iter().map(|e| e.original_date).collect();
    dates.extend(reminded(tx, old.id).await?);
    let is_gone = |date: &Date| *date >= today && !new.plans(*date) && !old.schedule.is_kept(*date);
    for date in dates.into_iter().filter(is_gone) {
        for sql in [
            "DELETE FROM schedule_exceptions WHERE schedule_id = ?1 AND original_date = ?2",
            "DELETE FROM scheduled_notifications WHERE schedule_id = ?1 AND occurrence_date = ?2",
        ] {
            sqlx::query(sql).bind(old.id.to_string()).bind(date.to_string()).execute(&mut *tx).await?;
        }
    }
    Ok(())
}

/// The plan ends yesterday. What was done stays.
async fn end(tx: &mut SqliteConnection, old: &Planned, today: Date, now: &Now) -> Result<(), CoreError> {
    let yesterday = today.yesterday().map_err(|_| CoreError::Corrupt("date"))?;
    let ended = Schedule {
        end_date: Some(old.schedule.end_date.map_or(yesterday, |end| end.min(yesterday))),
        ..old.schedule.clone()
    };
    sqlx::query("UPDATE workout_schedules SET end_date = ?2, updated_at_ms = ?3 WHERE id = ?1")
        .bind(old.id.to_string())
        .bind(ended.end_date.map(|d| d.to_string()))
        .bind(now.wall_ms)
        .execute(&mut *tx)
        .await?;
    clean(tx, old, &ended, today).await
}

pub async fn schedule_end(storage: &Storage, now: &Now, request: ScheduleRequest) -> Result<(), CoreError> {
    let mut tx = storage.writer().begin().await?;
    let board = Board::load(&mut tx, now).await?;
    finish(&mut tx, now, board.plan(request.id)?, board.today).await?;
    tx.commit().await?;
    Ok(())
}

/// Ends every plan that still uses this routine.
pub(crate) async fn end_of_routine(
    tx: &mut SqliteConnection,
    now: &Now,
    routine: Uuid,
) -> Result<(), CoreError> {
    let board = Board::load(tx, now).await?;
    let is_open =
        |plan: &&Planned| plan.routine_id == Some(routine) && !has_ended(&plan.schedule, board.today);
    for plan in board.plans.iter().filter(is_open) {
        finish(tx, now, plan, board.today).await?;
    }
    Ok(())
}

async fn finish(tx: &mut SqliteConnection, now: &Now, plan: &Planned, today: Date) -> Result<(), CoreError> {
    let days = &plan.schedule;
    let has_past = days.start_date < today
        && days.start_date.series(1.day()).take_while(|day| *day < today).take(7).any(|day| days.plans(day));
    if !has_past && days.kept.is_empty() {
        sqlx::query("DELETE FROM workout_schedules WHERE id = ?1")
            .bind(plan.id.to_string())
            .execute(&mut *tx)
            .await?;
    } else {
        end(tx, plan, today, now).await?;
        // An earlier workout that waits on a later day ends too.
        for at in days.exceptions.iter().filter(|e| e.original_date < today && !days.is_kept(e.original_date))
        {
            if matches!(at.action, ExceptionAction::Move { date, .. } if date >= today) {
                set_exception(tx, plan.id, at.original_date, &ExceptionAction::Skip).await?;
            }
        }
    }
    Ok(())
}

async fn insert(tx: &mut SqliteConnection, wanted: &Wanted, now: &Now) -> Result<Uuid, CoreError> {
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO workout_schedules (id, title, activity_type, start_date, local_time, weekday_mask,
           created_at_ms, updated_at_ms) VALUES (?1, '', 'OTHER', '', '', 0, ?2, ?2)",
    )
    .bind(id.to_string())
    .bind(now.wall_ms)
    .execute(&mut *tx)
    .await?;
    update(tx, id, wanted, now).await?;
    Ok(id)
}

async fn update(tx: &mut SqliteConnection, id: Uuid, wanted: &Wanted, now: &Now) -> Result<(), CoreError> {
    let plan = &wanted.schedule;
    sqlx::query(
        "UPDATE workout_schedules SET title = ?2, activity_type = ?3, routine_id = ?4, start_date = ?5,
           end_date = ?6, local_time = ?7, weekday_mask = ?8, planned_minutes = ?9,
           reminder_minutes_before = ?10, is_rest_day = ?11, updated_at_ms = ?12 WHERE id = ?1",
    )
    .bind(id.to_string())
    .bind(&wanted.title)
    .bind(ActivityType::from(wanted.activity_type).as_str())
    .bind(wanted.routine_id.map(|id| id.to_string()))
    .bind(plan.start_date.to_string())
    .bind(plan.end_date.map(|d| d.to_string()))
    .bind(clock(plan.local_time))
    .bind(plan.weekday_mask)
    .bind(wanted.planned_minutes)
    .bind(plan.reminder_minutes_before)
    .bind(plan.is_rest_day)
    .bind(now.wall_ms)
    .execute(tx)
    .await?;
    Ok(())
}

async fn set_exception(
    tx: &mut SqliteConnection,
    plan: Uuid,
    original: Date,
    action: &ExceptionAction,
) -> Result<(), CoreError> {
    let (name, date, time) = match action {
        ExceptionAction::Skip => ("SKIP", None, None),
        ExceptionAction::Move { date, time } => ("MOVE", Some(date.to_string()), time.map(clock)),
    };
    sqlx::query("INSERT OR REPLACE INTO schedule_exceptions VALUES (?1, ?2, ?3, ?4, ?5)")
        .bind(plan.to_string())
        .bind(original.to_string())
        .bind(name)
        .bind(date)
        .bind(time)
        .execute(tx)
        .await?;
    Ok(())
}

async fn delete_exception(
    tx: &mut SqliteConnection,
    plan: Uuid,
    original: Date,
    only_skip: bool,
) -> Result<(), CoreError> {
    sqlx::query(
        "DELETE FROM schedule_exceptions
         WHERE schedule_id = ?1 AND original_date = ?2 AND (action = 'SKIP' OR NOT ?3)",
    )
    .bind(plan.to_string())
    .bind(original.to_string())
    .bind(only_skip)
    .execute(tx)
    .await?;
    Ok(())
}

pub async fn occurrence_change(
    storage: &Storage,
    now: &Now,
    request: OccurrenceChangeRequest,
) -> Result<(), CoreError> {
    let mut tx = storage.writer().begin().await?;
    change_occurrence(&mut tx, now, request).await?;
    tx.commit().await?;
    Ok(())
}

pub(crate) async fn change_occurrence(
    tx: &mut SqliteConnection,
    now: &Now,
    request: OccurrenceChangeRequest,
) -> Result<(), CoreError> {
    let board = Board::load(tx, now).await?;
    let (plan, at) = board.find(&request.occurrence)?;
    let (id, original, is_rest) = (plan.id, at.original_date, plan.schedule.is_rest_day);
    let is_linked = plan.sessions.contains_key(&original);
    match request.action {
        OccurrenceAction::Skip | OccurrenceAction::Move if plan.schedule.is_kept(original) => {
            return Err(IS_DONE);
        }
        OccurrenceAction::Skip => set_exception(tx, id, original, &ExceptionAction::Skip).await?,
        OccurrenceAction::Move => {
            let to = date(request.new_date.as_deref().unwrap_or_default(), "newDate")?;
            let at = request.new_time.as_deref().map(|at| time(at, "newTime")).transpose()?;
            if is_rest {
                return invalid("occurrence", "invalid");
            }
            if !(board.today..=board.today.saturating_add(MOVE_AHEAD_DAYS.days())).contains(&to) {
                return invalid("newDate", "outOfRange");
            }
            set_exception(tx, id, original, &ExceptionAction::Move { date: to, time: at }).await?;
        }
        OccurrenceAction::Done => {
            if is_rest || at.date > board.today {
                return invalid("occurrence", "invalid");
            }
            if !is_linked {
                sqlx::query("INSERT OR IGNORE INTO occurrences_done VALUES (?1, ?2, ?3)")
                    .bind(id.to_string())
                    .bind(original.to_string())
                    .bind(now.wall_ms)
                    .execute(&mut *tx)
                    .await?;
                delete_exception(tx, id, original, true).await?;
            }
        }
        OccurrenceAction::Restore if is_linked => return Err(IS_DONE),
        OccurrenceAction::Restore => {
            if plan.has_exception(original) {
                delete_exception(tx, id, original, false).await?;
            }
            sqlx::query("DELETE FROM occurrences_done WHERE schedule_id = ?1 AND original_date = ?2")
                .bind(id.to_string())
                .bind(original.to_string())
                .execute(tx)
                .await?;
        }
    }
    Ok(())
}

/// Checks that a new record may belong to this planned workout. Answers with the title of the plan.
pub(crate) async fn link(
    tx: &mut SqliteConnection,
    now: &Now,
    reference: &OccurrenceRef,
) -> Result<String, CoreError> {
    let board = Board::load(tx, now).await?;
    let (plan, at) = board.find(reference)?;
    if plan.schedule.is_rest_day {
        return Err(CoreError::NotFound);
    }
    if plan.sessions.contains_key(&at.original_date) {
        return Err(IS_DONE);
    }
    delete_exception(tx, plan.id, at.original_date, true).await?;
    Ok(plan.title.clone())
}
