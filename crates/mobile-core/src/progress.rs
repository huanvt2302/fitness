//! Totals, rows of weeks and personal records.

use fitness_contracts::{
    ActivityRecord, ActivityRecordKind, Analytics, AnalyticsRequest, PeriodKind, PeriodTotals,
    StrengthRecord, TypeTotals,
};
use fitness_domain::{ActivityType, progress};
use jiff::{ToSpan, civil::Date};
use sqlx::SqliteConnection;

use crate::{
    CoreError, Now, Storage, gym,
    text::{id, stored_date},
};

const PERIODS: u32 = 12;
const STRENGTH_DAYS: i64 = 84;
const STRENGTH_COUNT: i64 = 10;

/// What counts: finished, and not a copy of another record.
pub(crate) struct Counted {
    pub date: Date,
    pub activity_type: ActivityType,
    pub active_ms: i64,
    pub distance_m: Option<f64>,
}

pub(crate) async fn counted(
    connection: &mut SqliteConnection,
    from: Date,
    to: Date,
) -> Result<Vec<Counted>, CoreError> {
    let rows: Vec<(String, String, i64, Option<f64>)> = sqlx::query_as(
        "SELECT local_date, activity_type, active_ms, distance_m FROM activity_sessions
         WHERE status = 'COMPLETED' AND superseded_by IS NULL AND local_date BETWEEN ?1 AND ?2",
    )
    .bind(from.to_string())
    .bind(to.to_string())
    .fetch_all(connection)
    .await?;
    rows.into_iter()
        .map(|(date, kind, active_ms, distance_m)| {
            Ok(Counted {
                date: stored_date(&date)?,
                activity_type: ActivityType::parse(&kind).ok_or(CoreError::Corrupt("activity type"))?,
                active_ms,
                distance_m,
            })
        })
        .collect()
}

pub(crate) struct Sum {
    pub workouts: u32,
    pub active_ms: i64,
    pub distance_m: Option<f64>,
    pub without_distance: u32,
}

/// A distance that nobody measured is not zero.
pub(crate) fn sum<'a>(sessions: impl IntoIterator<Item = &'a Counted>) -> Sum {
    let mut sum = Sum { workouts: 0, active_ms: 0, distance_m: None, without_distance: 0 };
    for session in sessions {
        sum.workouts += 1;
        sum.active_ms += session.active_ms;
        match session.distance_m {
            Some(distance) => *sum.distance_m.get_or_insert(0.0) += distance,
            None if !matches!(session.activity_type, ActivityType::Gym | ActivityType::Other) => {
                sum.without_distance += 1;
            }
            None => {}
        }
    }
    sum
}

/// Longest time first, then in the usual order of the types.
pub(crate) fn types<'a>(sessions: impl Iterator<Item = &'a Counted> + Clone) -> Vec<TypeTotals> {
    let kinds = [
        ActivityType::Gym,
        ActivityType::Running,
        ActivityType::Walking,
        ActivityType::Cycling,
        ActivityType::Swimming,
        ActivityType::Other,
    ];
    let mut types: Vec<TypeTotals> = kinds
        .into_iter()
        .map(|kind| (kind, sum(sessions.clone().filter(|s| s.activity_type == kind))))
        .filter(|(_, sum)| sum.workouts > 0)
        .map(|(kind, sum)| TypeTotals {
            activity_type: kind.into(),
            workouts: sum.workouts,
            active_ms: sum.active_ms,
            distance_m: sum.distance_m,
        })
        .collect();
    types.sort_by_key(|total| std::cmp::Reverse(total.active_ms));
    types
}

/// What counts, with the time in which a run was measured.
pub(crate) const MEASURED: &str =
    "(SELECT *, active_ms - COALESCE((SELECT no_signal_ms FROM running_sessions r
    WHERE r.session_id = a.id), 0) AS measured_ms FROM activity_sessions a
  WHERE status = 'COMPLETED' AND superseded_by IS NULL)";
/// An average above 12.5 m/s was not run, as in the recorder. A shorter run says little about the pace.
pub(crate) const HAS_PACE: &str = "activity_type = 'RUNNING' AND distance_m >= 1000 AND measured_ms > 0
    AND distance_m <= 12.5 * measured_ms / 1000.0";

pub async fn analytics_get(
    storage: &Storage,
    now: &Now,
    request: AnalyticsRequest,
) -> Result<Analytics, CoreError> {
    let today = now.today();
    let spans = match request.period {
        PeriodKind::Week => progress::weeks(today, PERIODS),
        PeriodKind::Month => progress::months(today, PERIODS),
    };
    let current = spans.last().copied().unwrap_or((today, today));
    let first = spans.first().map_or(today, |span| span.0);
    let mut connection = storage.reader().acquire().await?;
    let sessions = counted(&mut connection, first, current.1).await?;
    let within = |(from, to): (Date, Date)| sessions.iter().filter(move |s| (from..=to).contains(&s.date));

    let periods = spans.iter().map(|span| {
        let sum = sum(within(*span));
        PeriodTotals {
            from_date: span.0.to_string(),
            to_date: span.1.to_string(),
            workouts: sum.workouts,
            active_ms: sum.active_ms,
            distance_m: sum.distance_m,
            without_distance: sum.without_distance,
        }
    });
    let days: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT local_date FROM activity_sessions WHERE status = 'COMPLETED' AND superseded_by IS NULL",
    )
    .fetch_all(&mut *connection)
    .await?;
    let days: Vec<Date> = days.iter().map(|day| stored_date(day)).collect::<Result<_, _>>()?;
    let (weeks_in_a_row, best_weeks_in_a_row) = progress::weeks_in_a_row(days, today);
    Ok(Analytics {
        periods: periods.collect(),
        types: types(within(current)),
        weeks_in_a_row,
        best_weeks_in_a_row,
        records: records(&mut connection, (Date::ZERO, Date::MAX)).await?,
        strength: strength(&mut connection, today).await?,
    })
}

/// The records of the workouts between two days.
pub(crate) async fn records(
    connection: &mut SqliteConnection,
    (from, to): (Date, Date),
) -> Result<Vec<ActivityRecord>, CoreError> {
    let mut records = Vec::new();
    for (kind, value, condition, order) in [
        (
            ActivityRecordKind::LongestRun,
            "distance_m",
            "activity_type = 'RUNNING' AND distance_m > 0",
            "DESC",
        ),
        (ActivityRecordKind::FastestRun, "measured_ms / distance_m", HAS_PACE, "ASC"),
        (ActivityRecordKind::LongestWorkout, "active_ms * 1.0", "active_ms > 0", "DESC"),
    ] {
        let sql = format!(
            "SELECT id, local_date, {value} AS value FROM {MEASURED}
             WHERE {condition} AND local_date BETWEEN ?1 AND ?2 ORDER BY value {order}, started_at_ms, id LIMIT 1"
        );
        // Only the fixed texts above are put into it.
        let row: Option<(String, String, f64)> = sqlx::query_as(sqlx::AssertSqlSafe(sql))
            .bind(from.to_string())
            .bind(to.to_string())
            .fetch_optional(&mut *connection)
            .await?;
        if let Some((session, date, value)) = row {
            records.push(ActivityRecord { kind, session_id: id(&session)?, date, value });
        }
    }
    Ok(records)
}

/// The exercises that are done most now, with their records of all time.
async fn strength(connection: &mut SqliteConnection, today: Date) -> Result<Vec<StrengthRecord>, CoreError> {
    let since = today.saturating_sub(STRENGTH_DAYS.days());
    let exercises: Vec<String> = sqlx::query_scalar(
        "SELECT w.exercise_id FROM workout_sets s JOIN workout_exercises w ON w.id = s.workout_exercise_id
           JOIN activity_sessions a ON a.id = w.session_id
         WHERE a.status = 'COMPLETED' AND a.local_date > ?1 AND s.reps IS NOT NULL
         GROUP BY w.exercise_id ORDER BY COUNT(*) DESC, w.exercise_id LIMIT ?2",
    )
    .bind(since.to_string())
    .bind(STRENGTH_COUNT)
    .fetch_all(&mut *connection)
    .await?;
    let mut strength = Vec::with_capacity(exercises.len());
    for exercise in exercises {
        let exercise = id(&exercise)?;
        let [heaviest, most_reps] = gym::records(&gym::past_sets(connection, exercise).await?)?;
        let exercise = gym::find_exercise(connection, exercise).await?;
        strength.push(StrengthRecord { exercise, heaviest, most_reps });
    }
    Ok(strength)
}
