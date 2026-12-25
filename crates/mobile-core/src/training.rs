//! Year recap and training details. Both are calculated when they are opened, and nothing of them is stored.

use std::collections::{BTreeMap, BTreeSet};

use fitness_contracts::{
    BestRun, ExerciseSets, GymWeek, MuscleGroup, MuscleSets, Recap, RecapGym, RecapMonth, RecapRequest,
    RunWeek, Training, YearRecap,
};
use fitness_domain::{
    fitness::average_pace_s_per_km,
    progress::{week_start, weeks, weeks_in_a_row},
    training::{Split, best_ms, busiest, months_of},
};
use jiff::civil::Date;
use sqlx::SqliteConnection;

use crate::{
    CoreError, Now, Storage,
    gym::{self, ExerciseRow},
    progress::{HAS_PACE, MEASURED, counted, records, sum, types},
    text::{id, stored_date},
};

const WEEKS: u32 = 12;
const MUSCLE_WEEKS: usize = 4;
const EXERCISES: usize = 3;
const BEST_KM: [u32; 3] = [1, 5, 10];
const MUSCLES: [MuscleGroup; 7] = [
    MuscleGroup::Chest,
    MuscleGroup::Back,
    MuscleGroup::Legs,
    MuscleGroup::Shoulders,
    MuscleGroup::Arms,
    MuscleGroup::Core,
    MuscleGroup::FullBody,
];

/// The sets of one exercise on one day, or a sum of such rows.
#[derive(Default, Clone, Copy)]
struct Sets {
    sets: u32,
    without_weight: u32,
    /// `None` when none of them has a weight.
    lifted_g: Option<i64>,
}

fn total<'a>(rows: impl IntoIterator<Item = &'a Sets>) -> Sets {
    rows.into_iter().fold(Sets::default(), |sum, row| Sets {
        sets: sum.sets + row.sets,
        without_weight: sum.without_weight + row.without_weight,
        lifted_g: row.lifted_g.map_or(sum.lifted_g, |more| Some(sum.lifted_g.unwrap_or(0) + more)),
    })
}

struct DaySets {
    date: Date,
    exercise: fitness_contracts::Exercise,
    sets: Sets,
}

/// Also those of archived exercises.
async fn sets(connection: &mut SqliteConnection, from: Date, to: Date) -> Result<Vec<DaySets>, CoreError> {
    type Row = (String, String, String, String, bool, u32, u32, Option<i64>);
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT a.local_date, e.id, e.name, e.muscle_group, e.is_custom,
           COUNT(*), SUM(s.weight_g IS NULL), SUM(s.reps * s.weight_g)
         FROM activity_sessions a
         JOIN workout_exercises w ON w.session_id = a.id
         JOIN exercises e ON e.id = w.exercise_id
         JOIN workout_sets s ON s.workout_exercise_id = w.id
         WHERE a.status = 'COMPLETED' AND a.superseded_by IS NULL AND a.local_date BETWEEN ?1 AND ?2
         GROUP BY a.local_date, e.id",
    )
    .bind(from.to_string())
    .bind(to.to_string())
    .fetch_all(connection)
    .await?;
    rows.into_iter()
        .map(|(date, key, name, group, is_custom, sets, without_weight, lifted_g)| {
            let exercise: ExerciseRow = (key, name, group, is_custom);
            Ok(DaySets {
                date: stored_date(&date)?,
                exercise: gym::exercise(exercise)?,
                sets: Sets { sets, without_weight, lifted_g },
            })
        })
        .collect()
}

pub async fn recap_get(storage: &Storage, now: &Now, request: RecapRequest) -> Result<Recap, CoreError> {
    // One state for all queries, also while records are restored.
    let mut tx = storage.reader().begin().await?;
    let years: Vec<i32> = sqlx::query_scalar(
        "SELECT DISTINCT CAST(substr(local_date, 1, 4) AS INTEGER) FROM activity_sessions
         WHERE status = 'COMPLETED' AND superseded_by IS NULL ORDER BY 1 DESC",
    )
    .fetch_all(&mut *tx)
    .await?;
    let Some(year) = request.year.or(years.first().copied()) else {
        return Ok(Recap { years, recap: None });
    };
    if !years.contains(&year) {
        return Err(CoreError::NotFound);
    }
    let short = i16::try_from(year).map_err(|_| CoreError::Corrupt("year"))?;
    let day = |month, day| Date::new(short, month, day).map_err(|_| CoreError::Corrupt("year"));
    let span = (day(1, 1)?, day(12, 31)?);
    let today = now.today();

    let sessions = counted(&mut tx, span.0, span.1).await?;
    let days: BTreeSet<Date> = sessions.iter().map(|session| session.date).collect();
    let (Some(first), Some(last)) = (days.first(), days.last()) else {
        return Err(CoreError::Unexpected("a year without its workouts"));
    };
    let is_first_year = years.last() == Some(&year);
    let months: Vec<_> = months_of(short, is_first_year.then_some(first.month()), last.month(), today)
        .map(|month| (month, sum(sessions.iter().filter(|session| session.date.month() == month))))
        .collect();
    let busiest: Option<usize> =
        busiest(&months.iter().map(|(_, sum)| (sum.workouts, sum.active_ms)).collect::<Vec<_>>());
    let all = sum(&sessions);

    let rows = sets(&mut tx, span.0, span.1).await?;
    let gym_sets = total(rows.iter().map(|row| &row.sets));
    let mut exercises: BTreeMap<_, ExerciseSets> = BTreeMap::new();
    for row in rows {
        let entry = exercises.entry(row.exercise.id);
        entry.or_insert(ExerciseSets { exercise: row.exercise, sets: 0 }).sets += row.sets.sets;
    }
    // The map is in the order of the IDs, which decides between equal ones.
    let mut exercises: Vec<_> = exercises.into_values().collect();
    exercises.sort_by_key(|exercise| std::cmp::Reverse(exercise.sets));
    exercises.truncate(EXERCISES);

    let recap = YearRecap {
        year,
        so_far: short >= today.year(),
        workouts: all.workouts,
        active_ms: all.active_ms,
        active_days: u32::try_from(days.len()).unwrap_or(u32::MAX),
        best_weeks_in_a_row: weeks_in_a_row(days, today).1,
        busiest_month: busiest.map(|place| months[place].0.unsigned_abs().into()),
        months: months
            .into_iter()
            .map(|(month, sum)| RecapMonth {
                month: month.unsigned_abs().into(),
                workouts: sum.workouts,
                active_ms: sum.active_ms,
            })
            .collect(),
        types: types(sessions.iter()),
        without_distance: all.without_distance,
        records: records(&mut tx, span).await?,
        gym: (gym_sets.sets > 0).then_some(RecapGym {
            sets: gym_sets.sets,
            sets_without_weight: gym_sets.without_weight,
            lifted_g: gym_sets.lifted_g,
            exercises,
        }),
    };
    Ok(Recap { years, recap: Some(recap) })
}

pub async fn training_get(storage: &Storage, now: &Now) -> Result<Training, CoreError> {
    let weeks = weeks(now.today(), WEEKS);
    let span = (weeks[0].0, weeks[weeks.len() - 1].1);
    let mut tx = storage.reader().begin().await?;
    let rows = sets(&mut tx, span.0, span.1).await?;

    let since = weeks[weeks.len() - MUSCLE_WEEKS].0;
    let recent: Vec<_> = rows.iter().filter(|row| row.date >= since).collect();
    let muscles = MUSCLES.into_iter().filter(|_| !recent.is_empty()).map(|muscle_group| {
        let of_group = recent.iter().filter(|row| row.exercise.muscle_group == muscle_group);
        MuscleSets { muscle_group, sets: total(of_group.map(|row| &row.sets)).sets }
    });
    let gym_weeks = weeks.iter().filter(|_| !rows.is_empty()).map(|(from, to)| {
        let sum = total(rows.iter().filter(|row| (*from..=*to).contains(&row.date)).map(|row| &row.sets));
        GymWeek {
            week_start: from.to_string(),
            sets: sum.sets,
            sets_without_weight: sum.without_weight,
            lifted_g: if sum.sets == 0 { Some(0) } else { sum.lifted_g },
        }
    });
    let (muscles, gym_weeks) = (muscles.collect(), gym_weeks.collect());
    Ok(Training {
        muscles,
        gym_weeks,
        run_weeks: run_weeks(&mut tx, span).await?,
        best_runs: best_runs(&mut tx).await?,
    })
}

async fn run_weeks(
    connection: &mut SqliteConnection,
    (from, to): (Date, Date),
) -> Result<Vec<RunWeek>, CoreError> {
    let sql = format!(
        "SELECT local_date, distance_m, measured_ms FROM {MEASURED}
         WHERE {HAS_PACE} AND local_date BETWEEN ?1 AND ?2 ORDER BY started_at_ms, id"
    );
    // Only fixed texts are put into it.
    let rows: Vec<(String, f64, i64)> = sqlx::query_as(sqlx::AssertSqlSafe(sql))
        .bind(from.to_string())
        .bind(to.to_string())
        .fetch_all(connection)
        .await?;
    let mut weeks: BTreeMap<Date, (u32, f64, i64)> = BTreeMap::new();
    for (date, distance_m, measured_ms) in rows {
        let week = weeks.entry(week_start(stored_date(&date)?)).or_default();
        *week = (week.0 + 1, week.1 + distance_m, week.2 + measured_ms);
    }
    // From the sums, so that a long run weighs more than a short one.
    Ok(weeks
        .into_iter()
        .rev()
        .filter_map(|(week, (runs, distance_m, measured_ms))| {
            let pace_s_per_km = average_pace_s_per_km(measured_ms.unsigned_abs(), distance_m)?;
            Some(RunWeek { week_start: week.to_string(), runs, distance_m, pace_s_per_km })
        })
        .collect())
}

/// Of all time. They come from the kilometres, so they stay when a route is deleted.
async fn best_runs(connection: &mut SqliteConnection) -> Result<Vec<BestRun>, CoreError> {
    let rows: Vec<(String, String, i64, f64, i64, bool)> = sqlx::query_as(
        "SELECT a.id, a.local_date, p.position, p.distance_m, p.active_ms, p.has_gap
         FROM activity_sessions a JOIN run_splits p ON p.session_id = a.id
         WHERE a.status = 'COMPLETED' AND a.superseded_by IS NULL
         ORDER BY a.started_at_ms, a.id, p.position",
    )
    .fetch_all(connection)
    .await?;
    let mut best: [Option<BestRun>; BEST_KM.len()] = [const { None }; BEST_KM.len()];
    for run in rows.chunk_by(|a, b| a.0 == b.0) {
        let splits: Vec<Split> = run
            .iter()
            .map(|(_, _, position, distance_m, active_ms, has_gap)| Split {
                position: *position,
                distance_m: *distance_m,
                active_ms: *active_ms,
                has_gap: *has_gap,
            })
            .collect();
        for (best, kilometres) in best.iter_mut().zip(BEST_KM) {
            let Some(active_ms) = best_ms(&splits, kilometres as usize) else { continue };
            // Of equal ones, the earliest stays.
            if best.as_ref().is_none_or(|best| active_ms < best.active_ms) {
                let (session_id, date) = (id(&run[0].0)?, run[0].1.clone());
                *best = Some(BestRun { kilometres, active_ms, session_id, date });
            }
        }
    }
    Ok(best.into_iter().flatten().collect())
}
