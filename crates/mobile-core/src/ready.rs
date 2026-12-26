//! Gym workouts that can start at once (F31): from the plan, or made from the personal values. Only reads.

use std::collections::HashMap;

use fitness_contracts::{
    ActivityKind, Exercise, GymSuggestRequest, GymSuggestion, OccurrenceStatus, ReadyExercise, ReadyWorkout,
    Routine,
};
use fitness_domain::personal as rules;
use sqlx::SqliteConnection;
use uuid::Uuid;

use crate::{
    CoreError, Now, Storage, coach,
    gym::{self, ExerciseRow},
    personal,
    plans::Board,
    text::id,
};

/// The days of the plan that is not over. First the one that was done longest ago or never.
async fn plan_days(connection: &mut SqliteConnection, now: &Now) -> Result<Vec<Uuid>, CoreError> {
    let rows: Vec<String> = sqlx::query_scalar(
        "SELECT d.routine_id FROM coach_days d
           JOIN gym_routines r ON r.id = d.routine_id AND r.archived_at_ms IS NULL
           JOIN coach_plan p ON p.end_date >= ?1
         ORDER BY (SELECT MAX(a.started_at_ms) FROM coach_workouts c JOIN activity_sessions a ON a.id = c.session_id
           WHERE c.routine_id = d.routine_id AND a.status = 'COMPLETED'), d.weekday",
    )
    .bind(now.today().to_string())
    .fetch_all(connection)
    .await?;
    rows.iter().map(|routine| id(routine)).collect()
}

/// Names of the built-in exercises of the last gym workout.
async fn last_names(connection: &mut SqliteConnection) -> Result<Vec<String>, CoreError> {
    Ok(sqlx::query_scalar(
        "SELECT e.name FROM workout_exercises w JOIN exercises e ON e.id = w.exercise_id
         WHERE e.is_custom = 0 AND w.session_id = (
           SELECT a.id FROM activity_sessions a
           WHERE a.status = 'COMPLETED' AND EXISTS (SELECT 1 FROM workout_exercises x WHERE x.session_id = a.id)
           ORDER BY a.started_at_ms DESC, a.id DESC LIMIT 1)",
    )
    .fetch_all(connection)
    .await?)
}

/// What was lifted in the first set of the last time.
async fn last_weight(connection: &mut SqliteConnection, exercise: Uuid) -> Result<Option<i64>, CoreError> {
    let sets = gym::last_sets(connection, &exercise.to_string(), i64::MAX).await?;
    Ok(sets.first().and_then(|set| set.weight_g))
}

async fn from_routine(connection: &mut SqliteConnection, routine: Uuid) -> Result<ReadyWorkout, CoreError> {
    let Routine { name, exercises: targets, .. } = gym::routine(connection, routine).await?;
    let weights: HashMap<Uuid, i64> =
        coach::weights(connection, routine).await?.into_iter().map(|w| (w.exercise_id, w.weight_g)).collect();
    let mut exercises = Vec::with_capacity(targets.len());
    for target in targets {
        let weight_g = match weights.get(&target.exercise_id) {
            Some(weight_g) => Some(*weight_g),
            None => last_weight(connection, target.exercise_id).await?,
        };
        exercises.push(ReadyExercise {
            exercise: gym::find_exercise(connection, target.exercise_id).await?,
            target_sets: target.target_sets,
            target_reps: target.target_reps,
            rest_seconds: target.rest_seconds,
            weight_g,
        });
    }
    Ok(ReadyWorkout { routine_id: Some(routine), name: Some(name), kind: None, exercises })
}

async fn from_rules(
    connection: &mut SqliteConnection,
    built_in: &HashMap<String, Exercise>,
    day: rules::Day,
) -> Result<ReadyWorkout, CoreError> {
    let mut exercises = Vec::with_capacity(day.targets.len());
    for target in day.targets {
        let exercise = built_in.get(target.exercise).ok_or(CoreError::NotFound)?.clone();
        exercises.push(ReadyExercise {
            weight_g: last_weight(connection, exercise.id).await?,
            exercise,
            target_sets: Some(target.sets),
            target_reps: Some(target.reps),
            rest_seconds: Some(target.rest_seconds),
        });
    }
    Ok(ReadyWorkout { routine_id: None, name: None, kind: Some(day.kind.into()), exercises })
}

pub async fn gym_suggest(
    storage: &Storage,
    now: &Now,
    request: GymSuggestRequest,
) -> Result<GymSuggestion, CoreError> {
    // One state for all queries.
    let mut tx = storage.reader().begin().await?;
    let board = Board::load(&mut tx, now).await?;
    let planned = match request.occurrence {
        Some(occurrence) => {
            let (plan, _) = board.find(&occurrence)?;
            Some((occurrence, plan.title.clone(), plan.routine_id))
        }
        None => {
            let is_next = |status| status == OccurrenceStatus::Planned;
            let mut today = board.day(board.today).workouts.into_iter();
            today
                .find(|w| w.activity_type == ActivityKind::Gym && is_next(w.status))
                .map(|w| (w.occurrence, w.title, w.routine_id))
        }
    };
    let own = planned.as_ref().and_then(|(_, _, routine)| *routine);
    let days = plan_days(&mut tx, now).await?;
    let mut workouts = Vec::new();
    for routine in own.into_iter().chain(days.iter().copied().filter(|day| Some(*day) != own)) {
        workouts.push(from_routine(&mut tx, routine).await?);
    }
    let mut program = None;
    if days.is_empty() {
        let profile = personal::profile(&mut tx, now).await?;
        let (key, made) = rules::workouts(&personal::wishes(&profile), &last_names(&mut tx).await?);
        let rows: Vec<ExerciseRow> =
            sqlx::query_as("SELECT id, name, muscle_group, is_custom FROM exercises WHERE is_custom = 0")
                .fetch_all(&mut *tx)
                .await?;
        let built_in = rows
            .into_iter()
            .map(|row| Ok((row.1.clone(), gym::exercise(row)?)))
            .collect::<Result<HashMap<_, _>, CoreError>>()?;
        for day in made {
            workouts.push(from_rules(&mut tx, &built_in, day).await?);
        }
        program = Some(key.into());
    }
    let (occurrence, title) = planned.map(|(occurrence, title, _)| (occurrence, title)).unzip();
    Ok(GymSuggestion { occurrence, title, program, workouts })
}
