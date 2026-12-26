//! Exercises, routines, and the exercises and sets of a gym workout.

use fitness_contracts::{
    Exercise, ExerciseHistory, ExercisePoint, ExerciseRequest, ExerciseSaveRequest, GuidedSetRequest,
    GuidedShowRequest, GymExerciseAddRequest, GymExerciseRemoveRequest, GymRestRequest, GymSet,
    GymSetRequest, GymSetSaveRequest, GymWorkout, RecordSet, Routine, RoutineExercise, RoutineRequest,
    RoutineSaveRequest, SessionType, WorkoutExercise,
};
use fitness_domain::{
    guided::{is_complete, next_open},
    gym::{DoneSet, heaviest, most_reps},
};
use sqlx::SqliteConnection;
use uuid::Uuid;

use crate::{
    CoreError, Now, Storage, coach,
    text::{choice, id, invalid, name, number, read_choice},
};

const MAX_NAME: usize = 80;
const MAX_EXERCISES: usize = 30;
const MAX_SETS: i64 = 100;
const MAX_REST_SECONDS: u32 = 900;
const DEFAULT_REST_SECONDS: u32 = 90;
const MAX_WEIGHT_G: i64 = 1_000_000;
const HISTORY: usize = 20;

// Exercises

pub(crate) type ExerciseRow = (String, String, String, bool);

pub(crate) fn exercise((key, name, group, is_custom): ExerciseRow) -> Result<Exercise, CoreError> {
    Ok(Exercise { id: id(&key)?, name, muscle_group: read_choice(group)?, is_custom })
}

/// Also an archived one, for the history.
pub(crate) async fn find_exercise(
    connection: &mut SqliteConnection,
    exercise_id: Uuid,
) -> Result<Exercise, CoreError> {
    sqlx::query_as::<_, ExerciseRow>("SELECT id, name, muscle_group, is_custom FROM exercises WHERE id = ?1")
        .bind(exercise_id.to_string())
        .fetch_optional(connection)
        .await?
        .ok_or(CoreError::NotFound)
        .and_then(exercise)
}

/// The ID of a built-in exercise.
pub(crate) async fn built_in(connection: &mut SqliteConnection, key: &str) -> Result<Uuid, CoreError> {
    let found: Option<String> =
        sqlx::query_scalar("SELECT id FROM exercises WHERE name = ?1 AND is_custom = 0")
            .bind(key)
            .fetch_optional(connection)
            .await?;
    id(&found.ok_or(CoreError::NotFound)?)
}

pub async fn exercise_list(storage: &Storage, _now: &Now) -> Result<Vec<Exercise>, CoreError> {
    let rows: Vec<ExerciseRow> = sqlx::query_as(
        "SELECT id, name, muscle_group, is_custom FROM exercises WHERE archived_at_ms IS NULL ORDER BY id",
    )
    .fetch_all(storage.reader())
    .await?;
    rows.into_iter().map(exercise).collect()
}

pub async fn exercise_save(
    storage: &Storage,
    now: &Now,
    request: ExerciseSaveRequest,
) -> Result<Exercise, CoreError> {
    let name = name(&request.name, MAX_NAME, "name")?;
    let group = choice(&request.muscle_group)?;
    let exercise_id = request.id.unwrap_or_else(Uuid::now_v7);
    let sql = if request.id.is_some() {
        "UPDATE exercises SET name = ?2, muscle_group = ?3, updated_at_ms = ?4
         WHERE id = ?1 AND is_custom = 1 AND archived_at_ms IS NULL"
    } else {
        "INSERT INTO exercises (id, name, muscle_group, is_custom, created_at_ms, updated_at_ms)
         VALUES (?1, ?2, ?3, 1, ?4, ?4)"
    };
    let done = sqlx::query(sql)
        .bind(exercise_id.to_string())
        .bind(&name)
        .bind(group)
        .bind(now.wall_ms)
        .execute(storage.writer())
        .await?;
    if done.rows_affected() == 0 {
        return Err(CoreError::NotFound);
    }
    Ok(Exercise { id: exercise_id, name, muscle_group: request.muscle_group, is_custom: true })
}

pub async fn exercise_archive(
    storage: &Storage,
    now: &Now,
    request: ExerciseRequest,
) -> Result<(), CoreError> {
    let done = sqlx::query(
        "UPDATE exercises SET archived_at_ms = ?2, updated_at_ms = ?2
         WHERE id = ?1 AND is_custom = 1 AND archived_at_ms IS NULL",
    )
    .bind(request.id.to_string())
    .bind(now.wall_ms)
    .execute(storage.writer())
    .await?;
    if done.rows_affected() == 0 { Err(CoreError::NotFound) } else { Ok(()) }
}

/// One set of a completed workout.
pub(crate) struct PastSet {
    session: String,
    date: String,
    set: DoneSet,
}

/// All sets with repetitions of an exercise in completed workouts, oldest workout first.
pub(crate) async fn past_sets(
    connection: &mut SqliteConnection,
    exercise_id: Uuid,
) -> Result<Vec<PastSet>, CoreError> {
    let rows: Vec<(String, String, u32, Option<i64>, i64)> = sqlx::query_as(
        "SELECT a.id, a.local_date, s.reps, s.weight_g, s.completed_at_ms
         FROM workout_sets s JOIN workout_exercises w ON w.id = s.workout_exercise_id
           JOIN activity_sessions a ON a.id = w.session_id
         WHERE w.exercise_id = ?1 AND a.status = 'COMPLETED' AND s.reps IS NOT NULL
         ORDER BY a.started_at_ms, a.id, w.position, s.position",
    )
    .bind(exercise_id.to_string())
    .fetch_all(connection)
    .await?;
    let sets = rows.into_iter().map(|(session, date, reps, weight_g, completed_at_ms)| PastSet {
        session,
        date,
        set: DoneSet { reps, weight_g, completed_at_ms },
    });
    Ok(sets.collect())
}

/// The heaviest set and the one with the most repetitions.
pub(crate) fn records(sets: &[PastSet]) -> Result<[Option<RecordSet>; 2], CoreError> {
    let plain: Vec<DoneSet> = sets.iter().map(|past| past.set).collect();
    let record = |index: Option<usize>| {
        let past = index.and_then(|index| sets.get(index));
        past.map(|past| {
            Ok::<_, CoreError>(RecordSet {
                session_id: id(&past.session)?,
                date: past.date.clone(),
                reps: past.set.reps,
                weight_g: past.set.weight_g,
            })
        })
        .transpose()
    };
    Ok([record(heaviest(&plain))?, record(most_reps(&plain))?])
}

pub async fn exercise_history(
    storage: &Storage,
    _now: &Now,
    request: ExerciseRequest,
) -> Result<ExerciseHistory, CoreError> {
    let mut connection = storage.reader().acquire().await?;
    let exercise = find_exercise(&mut connection, request.id).await?;
    let sets = past_sets(&mut connection, request.id).await?;
    let [heaviest, most_reps] = records(&sets)?;
    let workouts: Vec<&[PastSet]> = sets.chunk_by(|a, b| a.session == b.session).collect();
    let mut points = Vec::new();
    for sets in workouts.iter().skip(workouts.len().saturating_sub(HISTORY)) {
        let [heavy, many] = records(sets)?;
        let Some(top) = heavy.or(many) else { continue };
        points.push(ExercisePoint {
            session_id: top.session_id,
            date: top.date,
            sets: u32::try_from(sets.len()).unwrap_or(u32::MAX),
            top_reps: top.reps,
            top_weight_g: top.weight_g,
        });
    }
    Ok(ExerciseHistory { exercise, heaviest, most_reps, points })
}

// Routines

type TargetRow = (String, Option<u32>, Option<u32>, Option<u32>);

pub(crate) async fn routine_exercises(
    connection: &mut SqliteConnection,
    routine: &str,
) -> Result<Vec<RoutineExercise>, CoreError> {
    let rows: Vec<TargetRow> = sqlx::query_as(
        "SELECT exercise_id, target_sets, target_reps, rest_seconds FROM gym_routine_exercises
         WHERE routine_id = ?1 ORDER BY position",
    )
    .bind(routine)
    .fetch_all(connection)
    .await?;
    rows.into_iter()
        .map(|(exercise, target_sets, target_reps, rest_seconds)| {
            Ok(RoutineExercise { exercise_id: id(&exercise)?, target_sets, target_reps, rest_seconds })
        })
        .collect()
}

pub async fn routine_list(storage: &Storage, _now: &Now) -> Result<Vec<Routine>, CoreError> {
    let mut connection = storage.reader().acquire().await?;
    let rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT id, name FROM gym_routines WHERE archived_at_ms IS NULL ORDER BY created_at_ms, id",
    )
    .fetch_all(&mut *connection)
    .await?;
    let mut routines = Vec::with_capacity(rows.len());
    for (key, name) in rows {
        let exercises = routine_exercises(&mut connection, &key).await?;
        routines.push(Routine { id: id(&key)?, name, exercises });
    }
    Ok(routines)
}

pub(crate) async fn routine(connection: &mut SqliteConnection, routine: Uuid) -> Result<Routine, CoreError> {
    let name = routine_name(connection, routine).await?;
    let exercises = routine_exercises(connection, &routine.to_string()).await?;
    Ok(Routine { id: routine, name, exercises })
}

pub(crate) async fn routine_name(
    connection: &mut SqliteConnection,
    routine: Uuid,
) -> Result<String, CoreError> {
    sqlx::query_scalar("SELECT name FROM gym_routines WHERE id = ?1 AND archived_at_ms IS NULL")
        .bind(routine.to_string())
        .fetch_optional(connection)
        .await?
        .ok_or(CoreError::NotFound)
}

pub async fn routine_save(
    storage: &Storage,
    now: &Now,
    request: RoutineSaveRequest,
) -> Result<Routine, CoreError> {
    let mut tx = storage.writer().begin().await?;
    let routine = save_routine(&mut tx, now, request).await?;
    tx.commit().await?;
    Ok(routine)
}

fn check_exercises(exercises: &[RoutineExercise]) -> Result<(), CoreError> {
    if exercises.len() > MAX_EXERCISES {
        return invalid("exercises", "limit");
    }
    for exercise in exercises {
        let ranges = [
            (exercise.target_sets, 1..=20, "targetSets"),
            (exercise.target_reps, 1..=1000, "targetReps"),
            (exercise.rest_seconds, 0..=MAX_REST_SECONDS, "restSeconds"),
        ];
        for (value, range, field) in ranges {
            value.map_or(Ok(()), |value| number(value, range, field))?;
        }
    }
    Ok(())
}

pub(crate) async fn save_routine(
    tx: &mut SqliteConnection,
    now: &Now,
    request: RoutineSaveRequest,
) -> Result<Routine, CoreError> {
    let name = name(&request.name, MAX_NAME, "name")?;
    if request.exercises.is_empty() {
        return invalid("exercises", "required");
    }
    check_exercises(&request.exercises)?;
    let routine = request.id.unwrap_or_else(Uuid::now_v7);
    if request.id.is_some() {
        routine_name(tx, routine).await?;
    }
    sqlx::query(
        "INSERT INTO gym_routines (id, name, created_at_ms, updated_at_ms) VALUES (?1, ?2, ?3, ?3)
         ON CONFLICT (id) DO UPDATE SET name = excluded.name, updated_at_ms = excluded.updated_at_ms",
    )
    .bind(routine.to_string())
    .bind(&name)
    .bind(now.wall_ms)
    .execute(&mut *tx)
    .await?;
    sqlx::query("DELETE FROM gym_routine_exercises WHERE routine_id = ?1")
        .bind(routine.to_string())
        .execute(&mut *tx)
        .await?;
    for (position, exercise) in (0_i64..).zip(&request.exercises) {
        find_exercise(tx, exercise.exercise_id).await?;
        sqlx::query("INSERT INTO gym_routine_exercises VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)")
            .bind(Uuid::now_v7().to_string())
            .bind(routine.to_string())
            .bind(exercise.exercise_id.to_string())
            .bind(position)
            .bind(exercise.target_sets)
            .bind(exercise.target_reps)
            .bind(exercise.rest_seconds)
            .execute(&mut *tx)
            .await?;
    }
    Ok(Routine { id: routine, name, exercises: request.exercises })
}

pub async fn routine_archive(storage: &Storage, now: &Now, request: RoutineRequest) -> Result<(), CoreError> {
    let mut tx = storage.writer().begin().await?;
    archive_routine(&mut tx, now, request.id).await?;
    tx.commit().await?;
    Ok(())
}

pub(crate) async fn archive_routine(
    tx: &mut SqliteConnection,
    now: &Now,
    routine: Uuid,
) -> Result<(), CoreError> {
    routine_name(tx, routine).await?;
    for sql in [
        "UPDATE gym_routines SET archived_at_ms = ?2, updated_at_ms = ?2 WHERE id = ?1",
        "UPDATE workout_schedules SET routine_id = NULL, updated_at_ms = ?2 WHERE routine_id = ?1",
    ] {
        sqlx::query(sql).bind(routine.to_string()).bind(now.wall_ms).execute(&mut *tx).await?;
    }
    Ok(())
}

// Workouts

/// Targets are copied, so changing the routine does not change history.
pub(crate) async fn copy_routine(
    tx: &mut SqliteConnection,
    routine: Uuid,
    session: Uuid,
) -> Result<(), CoreError> {
    let exercises = routine_exercises(tx, &routine.to_string()).await?;
    add_exercises(tx, session, &exercises).await
}

pub(crate) async fn add_exercises(
    tx: &mut SqliteConnection,
    session: Uuid,
    exercises: &[RoutineExercise],
) -> Result<(), CoreError> {
    check_exercises(exercises)?;
    for exercise in exercises {
        find_exercise(tx, exercise.exercise_id).await?;
        add_exercise(tx, session, exercise).await?;
    }
    Ok(())
}

async fn add_exercise(
    tx: &mut SqliteConnection,
    session: Uuid,
    exercise: &RoutineExercise,
) -> Result<(), CoreError> {
    sqlx::query(
        "INSERT INTO workout_exercises (id, session_id, exercise_id, position, target_sets, target_reps, rest_seconds)
         VALUES (?1, ?2, ?3, (SELECT COALESCE(MAX(position) + 1, 0) FROM workout_exercises WHERE session_id = ?2),
           ?4, ?5, ?6)",
    )
    .bind(Uuid::now_v7().to_string())
    .bind(session.to_string())
    .bind(exercise.exercise_id.to_string())
    .bind(exercise.target_sets)
    .bind(exercise.target_reps)
    .bind(exercise.rest_seconds)
    .execute(tx)
    .await?;
    Ok(())
}

/// Finishing leaves only exercises with sets.
pub(crate) async fn drop_empty(tx: &mut SqliteConnection, session: Uuid) -> Result<(), CoreError> {
    sqlx::query(
        "DELETE FROM workout_exercises WHERE session_id = ?1
           AND NOT EXISTS (SELECT 1 FROM workout_sets s WHERE s.workout_exercise_id = workout_exercises.id)",
    )
    .bind(session.to_string())
    .execute(tx)
    .await?;
    Ok(())
}

#[derive(sqlx::FromRow)]
struct WorkoutRow {
    id: String,
    exercise_id: String,
    name: String,
    muscle_group: String,
    is_custom: bool,
    target_sets: Option<u32>,
    target_reps: Option<u32>,
    rest_seconds: Option<u32>,
}

async fn sets_of(
    connection: &mut SqliteConnection,
    workout_exercise: &str,
) -> Result<Vec<GymSet>, CoreError> {
    let rows: Vec<(String, Option<u32>, Option<i64>, i64)> = sqlx::query_as(
        "SELECT id, reps, weight_g, completed_at_ms FROM workout_sets
         WHERE workout_exercise_id = ?1 ORDER BY position",
    )
    .bind(workout_exercise)
    .fetch_all(connection)
    .await?;
    rows.into_iter()
        .map(|(key, reps, weight_g, completed_at_ms)| {
            Ok(GymSet { id: id(&key)?, reps, weight_g, completed_at_ms })
        })
        .collect()
}

/// The sets of the last completed workout before this moment that says how often this exercise was repeated.
pub(crate) async fn last_sets(
    connection: &mut SqliteConnection,
    exercise: &str,
    before_ms: i64,
) -> Result<Vec<GymSet>, CoreError> {
    let last: Option<String> = sqlx::query_scalar(
        "SELECT w.id FROM workout_exercises w JOIN activity_sessions a ON a.id = w.session_id
         WHERE w.exercise_id = ?1 AND a.status = 'COMPLETED' AND a.started_at_ms < ?2
           AND EXISTS (SELECT 1 FROM workout_sets s WHERE s.workout_exercise_id = w.id AND s.reps IS NOT NULL)
         ORDER BY a.started_at_ms DESC, a.id DESC, w.position LIMIT 1",
    )
    .bind(exercise)
    .bind(before_ms)
    .fetch_optional(&mut *connection)
    .await?;
    match last {
        Some(last) => {
            let sets = sets_of(connection, &last).await?;
            Ok(sets.into_iter().filter(|set| set.reps.is_some()).collect())
        }
        None => Ok(Vec::new()),
    }
}

/// The next set most likely repeats the one of last time, then the one before it. Sets of today without numbers say
/// nothing.
fn suggestion(sets: &[GymSet], last: &[GymSet], target_reps: Option<u32>) -> (Option<u32>, Option<i64>) {
    let before = sets.last().filter(|set| set.reps.is_some());
    match last.get(sets.len()).or(before).or(last.last()) {
        Some(set) => (set.reps, set.weight_g),
        None => (target_reps, None),
    }
}

pub(crate) async fn workout(
    connection: &mut SqliteConnection,
    now: &Now,
    session: Uuid,
) -> Result<GymWorkout, CoreError> {
    let is_open = is_open(connection, session).await?;
    let session_type = session_type(connection, session).await?;
    let timer: Option<(Option<i64>, Option<String>)> =
        sqlx::query_as("SELECT rest_ends_ms, current_exercise_id FROM open_timers WHERE session_id = ?1")
            .bind(session.to_string())
            .fetch_optional(&mut *connection)
            .await?;
    let (rest, current) = timer.unwrap_or_default();
    let rows: Vec<WorkoutRow> = sqlx::query_as(
        "SELECT w.id, w.exercise_id, e.name, e.muscle_group, e.is_custom, w.target_sets, w.target_reps, w.rest_seconds
         FROM workout_exercises w JOIN exercises e ON e.id = w.exercise_id
         WHERE w.session_id = ?1 ORDER BY w.position",
    )
    .bind(session.to_string())
    .fetch_all(&mut *connection)
    .await?;
    let mut exercises = Vec::with_capacity(rows.len());
    for row in rows {
        let sets = sets_of(connection, &row.id).await?;
        let (suggested_reps, suggested_weight_g) = if is_open {
            match coach::weight_for(connection, session, &row.exercise_id).await? {
                // The first set follows the coach, and the next ones the set before.
                Some(weight_g) if sets.iter().all(|set| set.reps.is_none()) => {
                    (row.target_reps, Some(weight_g))
                }
                Some(_) => suggestion(&sets, &[], None),
                None => {
                    let last = last_sets(connection, &row.exercise_id, i64::MAX).await?;
                    suggestion(&sets, &last, row.target_reps)
                }
            }
        } else {
            (None, None)
        };
        exercises.push(WorkoutExercise {
            id: id(&row.id)?,
            exercise: exercise((row.exercise_id, row.name, row.muscle_group, row.is_custom))?,
            target_sets: row.target_sets,
            target_reps: row.target_reps,
            rest_seconds: row.rest_seconds,
            is_complete: is_complete(sets.len(), row.target_sets),
            sets,
            suggested_reps,
            suggested_weight_g,
        });
    }
    let rest_ends_at_ms = rest.filter(|end| *end > now.wall_ms);
    let current_exercise_id = if is_open && session_type == Some(SessionType::GuidedWorkout) {
        let open = exercises.iter().find(|exercise| !exercise.is_complete);
        let stored = current.as_deref().map(id).transpose()?;
        stored.or(open.or(exercises.first()).map(|exercise| exercise.id))
    } else {
        None
    };
    Ok(GymWorkout {
        session_id: session,
        is_open,
        session_type,
        current_exercise_id,
        exercises,
        rest_ends_at_ms,
    })
}

pub(crate) async fn session_type(
    connection: &mut SqliteConnection,
    session: Uuid,
) -> Result<Option<SessionType>, CoreError> {
    let kind: Option<String> = sqlx::query_scalar("SELECT session_type FROM activity_sessions WHERE id = ?1")
        .bind(session.to_string())
        .fetch_one(connection)
        .await?;
    kind.map(read_choice).transpose()
}

/// Whether this gym workout is still open. Sets can also be changed after it is finished.
async fn is_open(connection: &mut SqliteConnection, session: Uuid) -> Result<bool, CoreError> {
    sqlx::query_scalar("SELECT status <> 'COMPLETED' FROM activity_sessions WHERE id = ?1 AND source = 'GYM'")
        .bind(session.to_string())
        .fetch_optional(connection)
        .await?
        .ok_or(CoreError::NotFound)
}

pub async fn gym_exercise_add(
    storage: &Storage,
    now: &Now,
    request: GymExerciseAddRequest,
) -> Result<GymWorkout, CoreError> {
    let session = request.session_id;
    let mut tx = storage.writer().begin().await?;
    is_open(&mut tx, session).await?;
    let count: u32 = sqlx::query_scalar("SELECT COUNT(*) FROM workout_exercises WHERE session_id = ?1")
        .bind(session.to_string())
        .fetch_one(&mut *tx)
        .await?;
    if count as usize + request.exercises.len() > MAX_EXERCISES {
        return invalid("exercises", "limit");
    }
    add_exercises(&mut tx, session, &request.exercises).await?;
    let workout = workout(&mut tx, now, session).await?;
    tx.commit().await?;
    Ok(workout)
}

pub async fn gym_exercise_remove(
    storage: &Storage,
    now: &Now,
    request: GymExerciseRemoveRequest,
) -> Result<GymWorkout, CoreError> {
    let session = request.session_id;
    let mut tx = storage.writer().begin().await?;
    is_open(&mut tx, session).await?;
    let done = sqlx::query("DELETE FROM workout_exercises WHERE id = ?1 AND session_id = ?2")
        .bind(request.workout_exercise_id.to_string())
        .bind(session.to_string())
        .execute(&mut *tx)
        .await?;
    if done.rows_affected() == 0 {
        return Err(CoreError::NotFound);
    }
    let workout = workout(&mut tx, now, session).await?;
    tx.commit().await?;
    Ok(workout)
}

pub async fn gym_set_save(
    storage: &Storage,
    now: &Now,
    request: GymSetSaveRequest,
) -> Result<GymWorkout, CoreError> {
    number(request.reps, 1..=1000, "reps")?;
    if request.weight_g.is_some_and(|weight| !(1..=MAX_WEIGHT_G).contains(&weight)) {
        return invalid("weightG", "outOfRange");
    }
    let session = request.session_id;
    let mut tx = storage.writer().begin().await?;
    let is_open = is_open(&mut tx, session).await?;
    let place = request.workout_exercise_id.to_string();
    let rest: Option<u32> =
        sqlx::query_scalar("SELECT rest_seconds FROM workout_exercises WHERE id = ?1 AND session_id = ?2")
            .bind(&place)
            .bind(session.to_string())
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(CoreError::NotFound)?;
    if let Some(set) = request.set_id {
        let done = sqlx::query(
            "UPDATE workout_sets SET reps = ?3, weight_g = ?4 WHERE id = ?1 AND workout_exercise_id = ?2",
        )
        .bind(set.to_string())
        .bind(&place)
        .bind(request.reps)
        .bind(request.weight_g)
        .execute(&mut *tx)
        .await?;
        if done.rows_affected() == 0 {
            return Err(CoreError::NotFound);
        }
    } else {
        add_set(&mut tx, now, &place, Some(request.reps), request.weight_g).await?;
        if is_open {
            set_rest(&mut tx, now, session, rest.unwrap_or(DEFAULT_REST_SECONDS)).await?;
        }
    }
    let workout = workout(&mut tx, now, session).await?;
    tx.commit().await?;
    Ok(workout)
}

async fn add_set(
    tx: &mut SqliteConnection,
    now: &Now,
    workout_exercise: &str,
    reps: Option<u32>,
    weight_g: Option<i64>,
) -> Result<(), CoreError> {
    let (count, next): (i64, i64) = sqlx::query_as(
        "SELECT COUNT(*), COALESCE(MAX(position) + 1, 0) FROM workout_sets WHERE workout_exercise_id = ?1",
    )
    .bind(workout_exercise)
    .fetch_one(&mut *tx)
    .await?;
    if count >= MAX_SETS {
        return invalid("sets", "limit");
    }
    sqlx::query(
        "INSERT INTO workout_sets (id, workout_exercise_id, position, reps, weight_g, completed_at_ms)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
    )
    .bind(Uuid::now_v7().to_string())
    .bind(workout_exercise)
    .bind(next)
    .bind(reps)
    .bind(weight_g)
    .bind(now.wall_ms)
    .execute(tx)
    .await?;
    Ok(())
}

// Guided workout

/// The open guided workout and the place of this exercise in it.
async fn guided(
    tx: &mut SqliteConnection,
    now: &Now,
    session: Uuid,
    exercise: Uuid,
) -> Result<(GymWorkout, usize), CoreError> {
    let workout = workout(tx, now, session).await?;
    let place = workout.exercises.iter().position(|one| one.id == exercise);
    let is_guided = workout.is_open && workout.session_type == Some(SessionType::GuidedWorkout);
    place.filter(|_| is_guided).map(|place| (workout, place)).ok_or(CoreError::NotFound)
}

async fn set_current(tx: &mut SqliteConnection, session: Uuid, exercise: Uuid) -> Result<(), CoreError> {
    sqlx::query("UPDATE open_timers SET current_exercise_id = ?2 WHERE session_id = ?1")
        .bind(session.to_string())
        .bind(exercise.to_string())
        .execute(tx)
        .await?;
    Ok(())
}

/// One tap: the set was done, and nothing is said about repetitions or weight. Then the rest begins, and after the
/// last planned set the next exercise is shown.
pub async fn guided_set_done(
    storage: &Storage,
    now: &Now,
    request: GuidedSetRequest,
) -> Result<GymWorkout, CoreError> {
    let session = request.session_id;
    let mut tx = storage.writer().begin().await?;
    let (before, place) = guided(&mut tx, now, session, request.workout_exercise_id).await?;
    let exercise = &before.exercises[place];
    // Tapped twice, or the answer was lost.
    if exercise.sets.len() >= request.number as usize {
        return Ok(before);
    }
    add_set(&mut tx, now, &exercise.id.to_string(), None, None).await?;
    let completed: Vec<bool> = before
        .exercises
        .iter()
        .enumerate()
        .map(|(n, one)| is_complete(one.sets.len() + usize::from(n == place), one.target_sets))
        .collect();
    let next = if completed[place] { next_open(place, &completed) } else { Some(place) };
    set_current(&mut tx, session, before.exercises[next.unwrap_or(place)].id).await?;
    let rest = exercise.rest_seconds.unwrap_or(DEFAULT_REST_SECONDS);
    // Nothing comes after the last set.
    set_rest(&mut tx, now, session, if next.is_some() { rest } else { 0 }).await?;
    let workout = workout(&mut tx, now, session).await?;
    tx.commit().await?;
    Ok(workout)
}

/// Shows another exercise. It completes nothing, and a rest goes on.
pub async fn guided_show(
    storage: &Storage,
    now: &Now,
    request: GuidedShowRequest,
) -> Result<GymWorkout, CoreError> {
    let session = request.session_id;
    let mut tx = storage.writer().begin().await?;
    guided(&mut tx, now, session, request.workout_exercise_id).await?;
    set_current(&mut tx, session, request.workout_exercise_id).await?;
    let workout = workout(&mut tx, now, session).await?;
    tx.commit().await?;
    Ok(workout)
}

pub async fn gym_set_delete(
    storage: &Storage,
    now: &Now,
    request: GymSetRequest,
) -> Result<GymWorkout, CoreError> {
    let session = request.session_id;
    let mut tx = storage.writer().begin().await?;
    let is_open = is_open(&mut tx, session).await?;
    let from: Option<String> = sqlx::query_scalar(
        "DELETE FROM workout_sets WHERE id = ?1
           AND workout_exercise_id IN (SELECT id FROM workout_exercises WHERE session_id = ?2)
         RETURNING workout_exercise_id",
    )
    .bind(request.set_id.to_string())
    .bind(session.to_string())
    .fetch_optional(&mut *tx)
    .await?;
    let from = id(&from.ok_or(CoreError::NotFound)?)?;
    if is_open && session_type(&mut tx, session).await? == Some(SessionType::GuidedWorkout) {
        // The set was a mistake, so its rest is one too, and it can be done again.
        set_rest(&mut tx, now, session, 0).await?;
        set_current(&mut tx, session, from).await?;
    }
    let workout = workout(&mut tx, now, session).await?;
    tx.commit().await?;
    Ok(workout)
}

/// 0 ends the rest.
pub(crate) async fn set_rest(
    tx: &mut SqliteConnection,
    now: &Now,
    session: Uuid,
    seconds: u32,
) -> Result<(), CoreError> {
    let end = (seconds > 0).then(|| now.wall_ms + i64::from(seconds) * 1000);
    sqlx::query("UPDATE open_timers SET rest_ends_ms = ?2 WHERE session_id = ?1")
        .bind(session.to_string())
        .bind(end)
        .execute(tx)
        .await?;
    Ok(())
}

pub async fn gym_rest(
    storage: &Storage,
    now: &Now,
    request: GymRestRequest,
) -> Result<GymWorkout, CoreError> {
    number(request.seconds, 0..=MAX_REST_SECONDS, "seconds")?;
    let session = request.session_id;
    let mut tx = storage.writer().begin().await?;
    if !is_open(&mut tx, session).await? {
        return Err(CoreError::NotFound);
    }
    set_rest(&mut tx, now, session, request.seconds).await?;
    let workout = workout(&mut tx, now, session).await?;
    tx.commit().await?;
    Ok(workout)
}
