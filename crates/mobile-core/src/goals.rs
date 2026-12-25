//! Weekly goals and habits.

use fitness_contracts::{
    Goal, GoalKind, GoalRequest, GoalSaveRequest, GoalWeek, Goals, Habit, HabitCheckRequest, HabitRequest,
    HabitSaveRequest, HabitWeek,
};
use fitness_domain::{ActivityType, progress};
use jiff::{ToSpan, civil::Date};
use sqlx::SqliteConnection;
use uuid::Uuid;

use crate::{
    CoreError, Now, Storage,
    progress::{Counted, counted},
    text::{choice, date, id, invalid, name, number, read_choice, stored_date},
};

const WEEKS: u32 = 8;
const MAX_HABITS: i64 = 20;
/// A day can be ticked today and this many days later.
const DAYS_BACK: i64 = 6;

struct Period {
    kind: GoalKind,
    target: u32,
    paused: bool,
    from: Date,
    to: Option<Date>,
}

async fn periods(connection: &mut SqliteConnection) -> Result<Vec<Period>, CoreError> {
    let rows: Vec<(String, u32, bool, String, Option<String>)> = sqlx::query_as(
        "SELECT kind, target, paused, effective_from, effective_to FROM fitness_goals ORDER BY effective_from",
    )
    .fetch_all(connection)
    .await?;
    rows.into_iter()
        .map(|(kind, target, paused, from, to)| {
            Ok(Period {
                kind: read_choice(kind)?,
                target,
                paused,
                from: stored_date(&from)?,
                to: to.as_deref().map(stored_date).transpose()?,
            })
        })
        .collect()
}

/// Workouts, whole minutes or whole metres, and the runs without a distance.
fn measure(kind: GoalKind, sessions: &[&Counted]) -> (i64, u32) {
    let runs = || sessions.iter().filter(|s| s.activity_type == ActivityType::Running);
    match kind {
        GoalKind::WeeklyWorkouts => (i64::try_from(sessions.len()).unwrap_or(i64::MAX), 0),
        GoalKind::WeeklyMinutes => (sessions.iter().map(|s| s.active_ms).sum::<i64>() / 60_000, 0),
        GoalKind::WeeklyRunDistance => {
            let metres: f64 = runs().filter_map(|s| s.distance_m).sum();
            let missing = runs().filter(|s| s.distance_m.is_none()).count();
            (metres as i64, u32::try_from(missing).unwrap_or(u32::MAX))
        }
    }
}

async fn list(connection: &mut SqliteConnection, now: &Now) -> Result<Goals, CoreError> {
    let today = now.today();
    let weeks = progress::weeks(today, WEEKS);
    let first = weeks.first().map_or(today, |week| week.0);
    let last = weeks.last().map_or(today, |week| week.1);
    let sessions = counted(connection, first, last).await?;
    let periods = periods(connection).await?;
    let mut goals = Vec::new();
    for current in periods.iter().filter(|period| period.to.is_none()) {
        let weeks = weeks.iter().map(|(from, to)| {
            let of_week: Vec<_> = sessions.iter().filter(|s| (*from..=*to).contains(&s.date)).collect();
            let (value, without_distance) = measure(current.kind, &of_week);
            let period = periods.iter().find(|period| {
                period.kind == current.kind && period.from <= *from && period.to.is_none_or(|end| end >= *to)
            });
            let (target, paused) = period.map_or((None, false), |p| (Some(p.target), p.paused));
            let reached = !paused && target.is_some_and(|target| value >= i64::from(target));
            GoalWeek { week_start: from.to_string(), value, without_distance, target, paused, reached }
        });
        let (kind, target, paused) = (current.kind, current.target, current.paused);
        goals.push(Goal { kind, target, paused, weeks: weeks.collect() });
    }
    goals.sort_by_key(|goal| goal.kind as u8);
    let habits = habits(connection, today, &weeks).await?;
    Ok(Goals { today: today.to_string(), goals, habits })
}

async fn habits(
    connection: &mut SqliteConnection,
    today: Date,
    weeks: &[(Date, Date)],
) -> Result<Vec<Habit>, CoreError> {
    let rows: Vec<(String, String, u32)> = sqlx::query_as(
        "SELECT id, name, days_per_week FROM habits WHERE archived_at_ms IS NULL ORDER BY created_at_ms, id",
    )
    .fetch_all(&mut *connection)
    .await?;
    let first = weeks.first().map_or(today, |week| week.0);
    let recent = today.saturating_sub(DAYS_BACK.days());
    let mut habits = Vec::with_capacity(rows.len());
    for (key, name, days_per_week) in rows {
        let days: Vec<String> = sqlx::query_scalar(
            "SELECT local_date FROM habit_days WHERE habit_id = ?1 AND local_date >= ?2 ORDER BY local_date",
        )
        .bind(&key)
        .bind(first.to_string())
        .fetch_all(&mut *connection)
        .await?;
        let days: Vec<Date> = days.iter().map(|day| stored_date(day)).collect::<Result<_, _>>()?;
        let weeks = weeks.iter().map(|(from, to)| {
            let count = days.iter().filter(|day| (from..=to).contains(day)).count();
            HabitWeek { week_start: from.to_string(), days: u32::try_from(count).unwrap_or(0) }
        });
        habits.push(Habit {
            id: id(&key)?,
            name,
            days_per_week,
            checked_dates: days
                .iter()
                .filter(|d| (recent..=today).contains(*d))
                .map(Date::to_string)
                .collect(),
            weeks: weeks.collect(),
        });
    }
    Ok(habits)
}

pub async fn goal_list(storage: &Storage, now: &Now) -> Result<Goals, CoreError> {
    list(&mut *storage.reader().acquire().await?, now).await
}

pub async fn goal_save(storage: &Storage, now: &Now, request: GoalSaveRequest) -> Result<Goals, CoreError> {
    let range = match request.kind {
        GoalKind::WeeklyWorkouts => 1..=21,
        GoalKind::WeeklyMinutes => 10..=5_000,
        GoalKind::WeeklyRunDistance => 1_000..=500_000,
    };
    number(request.target, range, "target")?;
    let mut tx = storage.writer().begin().await?;
    close(&mut tx, now, request.kind).await?;
    sqlx::query(
        "INSERT INTO fitness_goals (id, kind, target, paused, effective_from, created_at_ms)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
    )
    .bind(Uuid::now_v7().to_string())
    .bind(choice(&request.kind)?)
    .bind(request.target)
    .bind(request.paused)
    .bind(progress::week_start(now.today()).to_string())
    .bind(now.wall_ms)
    .execute(&mut *tx)
    .await?;
    let goals = list(&mut tx, now).await?;
    tx.commit().await?;
    Ok(goals)
}

/// A goal of this week is replaced. An older one ends last Sunday and stays in the past weeks.
async fn close(tx: &mut SqliteConnection, now: &Now, kind: GoalKind) -> Result<bool, CoreError> {
    let monday = progress::week_start(now.today());
    let kind = choice(&kind)?;
    let replaced = sqlx::query(
        "DELETE FROM fitness_goals WHERE kind = ?1 AND effective_to IS NULL AND effective_from >= ?2",
    )
    .bind(&kind)
    .bind(monday.to_string())
    .execute(&mut *tx)
    .await?;
    let ended =
        sqlx::query("UPDATE fitness_goals SET effective_to = ?2 WHERE kind = ?1 AND effective_to IS NULL")
            .bind(kind)
            .bind(monday.saturating_sub(1.day()).to_string())
            .execute(tx)
            .await?;
    Ok(replaced.rows_affected() + ended.rows_affected() > 0)
}

pub async fn goal_end(storage: &Storage, now: &Now, request: GoalRequest) -> Result<Goals, CoreError> {
    let mut tx = storage.writer().begin().await?;
    if !close(&mut tx, now, request.kind).await? {
        return Err(CoreError::NotFound);
    }
    let goals = list(&mut tx, now).await?;
    tx.commit().await?;
    Ok(goals)
}

async fn expect_habit(tx: &mut SqliteConnection, habit: Uuid) -> Result<(), CoreError> {
    let found: Option<bool> =
        sqlx::query_scalar("SELECT true FROM habits WHERE id = ?1 AND archived_at_ms IS NULL")
            .bind(habit.to_string())
            .fetch_optional(tx)
            .await?;
    found.map(|_| ()).ok_or(CoreError::NotFound)
}

pub async fn habit_save(storage: &Storage, now: &Now, request: HabitSaveRequest) -> Result<Goals, CoreError> {
    let name = name(&request.name, 80, "name")?;
    number(request.days_per_week, 1..=7, "daysPerWeek")?;
    let mut tx = storage.writer().begin().await?;
    if let Some(habit) = request.id {
        expect_habit(&mut tx, habit).await?;
    } else {
        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM habits WHERE archived_at_ms IS NULL")
            .fetch_one(&mut *tx)
            .await?;
        if count >= MAX_HABITS {
            return invalid("habits", "limit");
        }
    }
    sqlx::query(
        "INSERT INTO habits (id, name, days_per_week, created_at_ms, updated_at_ms) VALUES (?1, ?2, ?3, ?4, ?4)
         ON CONFLICT (id) DO UPDATE SET name = excluded.name, days_per_week = excluded.days_per_week,
           updated_at_ms = excluded.updated_at_ms",
    )
    .bind(request.id.unwrap_or_else(Uuid::now_v7).to_string())
    .bind(name)
    .bind(request.days_per_week)
    .bind(now.wall_ms)
    .execute(&mut *tx)
    .await?;
    let goals = list(&mut tx, now).await?;
    tx.commit().await?;
    Ok(goals)
}

pub async fn habit_archive(storage: &Storage, now: &Now, request: HabitRequest) -> Result<Goals, CoreError> {
    let mut tx = storage.writer().begin().await?;
    expect_habit(&mut tx, request.id).await?;
    sqlx::query("UPDATE habits SET archived_at_ms = ?2, updated_at_ms = ?2 WHERE id = ?1")
        .bind(request.id.to_string())
        .bind(now.wall_ms)
        .execute(&mut *tx)
        .await?;
    let goals = list(&mut tx, now).await?;
    tx.commit().await?;
    Ok(goals)
}

pub async fn habit_check(
    storage: &Storage,
    now: &Now,
    request: HabitCheckRequest,
) -> Result<Goals, CoreError> {
    let (day, today) = (date(&request.date, "date")?, now.today());
    if !(today.saturating_sub(DAYS_BACK.days())..=today).contains(&day) {
        return invalid("date", "outOfRange");
    }
    let mut tx = storage.writer().begin().await?;
    expect_habit(&mut tx, request.id).await?;
    let sql = if request.done {
        "INSERT OR IGNORE INTO habit_days VALUES (?1, ?2)"
    } else {
        "DELETE FROM habit_days WHERE habit_id = ?1 AND local_date = ?2"
    };
    sqlx::query(sql).bind(request.id.to_string()).bind(day.to_string()).execute(&mut *tx).await?;
    let goals = list(&mut tx, now).await?;
    tx.commit().await?;
    Ok(goals)
}
