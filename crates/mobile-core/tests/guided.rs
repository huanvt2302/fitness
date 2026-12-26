//! Guided workouts (F32): one tap for each set, and nothing that nobody said.
#![allow(clippy::unwrap_used, clippy::expect_used)]
mod common;

use common::{HOME, at, later, refusal, req, storage};
use fitness_contracts::{ActiveSession, Exercise, GymWorkout, RunState, SessionType};
use fitness_mobile_core::{
    CoreError, Now, Storage, coach, gym, progress, ready, training,
    workouts::{self, session_current},
};
use serde_json::{Value, json};
use sqlx::Connection;
use tempfile::TempDir;
use uuid::Uuid;

fn morning() -> Now {
    at("2027-01-04T07:00", HOME)
}

fn planned(exercise: &Exercise, sets: Option<u32>, rest: Option<u32>) -> Value {
    json!({ "exerciseId": exercise.id, "targetSets": sets, "targetReps": 10, "restSeconds": rest })
}

async fn exercises(store: &Storage) -> Vec<Exercise> {
    gym::exercise_list(store, &morning()).await.unwrap()
}

async fn start(store: &Storage, now: &Now, exercises: Vec<Value>) -> Result<ActiveSession, CoreError> {
    let request = json!({ "routineId": null, "occurrence": null, "utcOffsetMinutes": 420,
        "exercises": exercises, "sessionType": "GUIDED_WORKOUT" });
    workouts::gym_start(store, now, req(request)).await
}

/// Two exercises: 2 sets with 60 seconds rest, and 1 set with the usual rest.
async fn two(store: &Storage, now: &Now) -> GymWorkout {
    let all = exercises(store).await;
    let list = vec![planned(&all[0], Some(2), Some(60)), planned(&all[1], Some(1), None)];
    start(store, now, list).await.unwrap().gym.unwrap()
}

async fn done(store: &Storage, now: &Now, workout: &GymWorkout, place: usize, number: u32) -> GymWorkout {
    let request = json!({ "sessionId": workout.session_id, "number": number,
        "workoutExerciseId": workout.exercises[place].id });
    gym::guided_set_done(store, now, req(request)).await.unwrap()
}

fn current(workout: &GymWorkout) -> usize {
    workout.exercises.iter().position(|one| Some(one.id) == workout.current_exercise_id).unwrap()
}

fn rest(now: &Now, workout: &GymWorkout) -> Option<i64> {
    workout.rest_ends_at_ms.map(|end| (end - now.wall_ms) / 1000)
}

fn session(id: Uuid) -> Value {
    json!({ "sessionId": id })
}

fn finish(id: Uuid) -> Value {
    json!({ "sessionId": id, "title": null, "notes": null, "activeMs": null, "distanceM": null })
}

#[tokio::test]
async fn a_whole_workout_needs_one_tap_for_each_set() {
    let dir = TempDir::new().unwrap();
    let store = storage(&dir).await;
    let now = morning();
    let workout = two(&store, &now).await;
    assert_eq!((workout.session_type, current(&workout)), (Some(SessionType::GuidedWorkout), 0));

    let workout = done(&store, &now, &workout, 0, 1).await;
    let set = &workout.exercises[0].sets[0];
    assert_eq!((set.reps, set.weight_g), (None, None), "the plan of 10 is not what was done");
    assert_eq!((rest(&now, &workout), current(&workout)), (Some(60), 0));
    assert!(!workout.exercises[0].is_complete);

    // The rest ends. Nothing is completed by it.
    let now = later(&now, 2);
    let workout = session_current(&store, &now).await.unwrap().unwrap().gym.unwrap();
    assert_eq!((workout.exercises[0].sets.len(), rest(&now, &workout)), (1, None));

    let workout = done(&store, &now, &workout, 0, 2).await;
    assert!(workout.exercises[0].is_complete);
    assert_eq!((rest(&now, &workout), current(&workout)), (Some(60), 1), "the next one comes after the rest");
    // The last set of all has no rest after it, and the workout stays open.
    let workout = done(&store, &now, &workout, 1, 1).await;
    assert_eq!((rest(&now, &workout), current(&workout), workout.is_open), (None, 1, true));

    let now = later(&now, 5);
    let detail = workouts::session_finish(&store, &now, req(finish(workout.session_id))).await.unwrap();
    assert_eq!(detail.activity.active_ms, 7 * 60_000);
    assert_eq!(detail.activity.session_type, Some(SessionType::GuidedWorkout));
    assert!(detail.gym.unwrap().exercises.iter().all(|one| one.is_complete));
}

#[tokio::test]
async fn a_repeated_tap_is_one_set_and_moving_on_completes_nothing() {
    let dir = TempDir::new().unwrap();
    let store = storage(&dir).await;
    let now = morning();
    let workout = two(&store, &now).await;
    done(&store, &now, &workout, 0, 1).await;
    let soon = later(&now, 1);
    let again = done(&store, &soon, &workout, 0, 1).await;
    assert_eq!((again.exercises[0].sets.len(), rest(&soon, &again)), (1, None), "no new rest either");

    let show = |place: usize| json!({ "sessionId": workout.session_id, "workoutExerciseId": workout.exercises[place].id });
    let shown = gym::guided_show(&store, &now, req(show(1))).await.unwrap();
    assert_eq!((current(&shown), rest(&now, &shown)), (1, Some(60)), "a rest goes on");
    assert!(shown.exercises.iter().all(|one| !one.is_complete));
    // After the second one, the one that was passed over comes again.
    let back = done(&store, &now, &workout, 1, 1).await;
    assert_eq!(current(&back), 0);

    let now = later(&now, 10);
    let detail = workouts::session_finish(&store, &now, req(finish(workout.session_id))).await.unwrap();
    let kept: Vec<bool> = detail.gym.unwrap().exercises.iter().map(|one| one.is_complete).collect();
    assert_eq!(kept, [false, true], "one of two sets is not a completed exercise");
}

#[tokio::test]
async fn undo_and_pause_end_the_rest() {
    let dir = TempDir::new().unwrap();
    let store = storage(&dir).await;
    let now = morning();
    let workout = two(&store, &now).await;
    done(&store, &now, &workout, 0, 1).await;
    let workout = done(&store, &now, &workout, 0, 2).await;
    assert_eq!(current(&workout), 1);
    let undo = json!({ "sessionId": workout.session_id, "setId": workout.exercises[0].sets[1].id });
    let workout = gym::gym_set_delete(&store, &now, req(undo)).await.unwrap();
    assert_eq!((current(&workout), workout.exercises[0].sets.len(), rest(&now, &workout)), (0, 1, None));

    let workout = done(&store, &now, &workout, 0, 2).await;
    let paused = workouts::session_pause(&store, &now, req(session(workout.session_id))).await.unwrap();
    assert_eq!((paused.state, paused.gym.unwrap().rest_ends_at_ms), (RunState::Paused, None));
    let now = later(&now, 30);
    let resumed = workouts::session_resume(&store, &now, req(session(workout.session_id))).await.unwrap();
    assert_eq!((resumed.active_ms, current(&resumed.gym.unwrap())), (0, 1));
}

#[tokio::test]
async fn the_end_of_the_app_loses_neither_the_place_nor_the_rest() {
    let dir = TempDir::new().unwrap();
    let store = storage(&dir).await;
    let now = morning();
    let workout = two(&store, &now).await;
    done(&store, &now, &workout, 0, 1).await;
    let show = json!({ "sessionId": workout.session_id, "workoutExerciseId": workout.exercises[1].id });
    gym::guided_show(&store, &now, req(show)).await.unwrap();
    store.close().await;
    let store = storage(&dir).await;
    let mut now = now;
    now.wall_ms += 20_000;
    now.mono_ms += 20_000;
    let open = session_current(&store, &now).await.unwrap().unwrap();
    let gym = open.gym.unwrap();
    assert_eq!((open.active_ms, current(&gym), rest(&now, &gym)), (20_000, 1, Some(40)));
}

#[tokio::test]
async fn only_an_open_guided_workout_with_exercises_can_be_led() {
    let dir = TempDir::new().unwrap();
    let store = storage(&dir).await;
    let now = morning();
    assert_eq!(refusal(start(&store, &now, vec![]).await), "exercises/required");
    assert_eq!(session_current(&store, &now).await.unwrap(), None, "nothing stays open");
    let quick =
        json!({ "routineId": null, "occurrence": null, "utcOffsetMinutes": 420, "sessionType": "QUICK_LOG" });
    assert_eq!(refusal(workouts::gym_start(&store, &now, req(quick)).await), "sessionType/invalid");

    let bench = planned(&exercises(&store).await[0], None, Some(0));
    let detailed =
        json!({ "routineId": null, "occurrence": null, "utcOffsetMinutes": 420, "exercises": [bench] });
    let open = workouts::gym_start(&store, &now, req(detailed)).await.unwrap().gym.unwrap();
    assert_eq!((open.session_type, open.current_exercise_id), (None, None));
    let tap = json!({ "sessionId": open.session_id, "workoutExerciseId": open.exercises[0].id, "number": 1 });
    assert_eq!(refusal(gym::guided_set_done(&store, &now, req(tap)).await), "not found");
    workouts::session_discard(&store, &now, req(session(open.session_id))).await.unwrap();

    // Without a plan one set is enough, and a rest of 0 seconds is none.
    let all = exercises(&store).await;
    let list = vec![planned(&all[0], None, Some(0)), planned(&all[1], Some(1), None)];
    let workout = start(&store, &now, list).await.unwrap().gym.unwrap();
    let workout = done(&store, &now, &workout, 0, 1).await;
    assert_eq!((workout.exercises[0].is_complete, rest(&now, &workout), current(&workout)), (true, None, 1));
}

#[tokio::test]
async fn sets_without_numbers_are_no_record_no_weight_and_no_suggestion() {
    let dir = TempDir::new().unwrap();
    let store = storage(&dir).await;
    let now = morning();
    let all = exercises(&store).await;
    // Before: 8 times 80 kg.
    let detailed = json!({ "routineId": null, "occurrence": null, "utcOffsetMinutes": 420,
        "exercises": [planned(&all[0], Some(2), None)] });
    let before = workouts::gym_start(&store, &now, req(detailed)).await.unwrap().gym.unwrap();
    let set = json!({ "sessionId": before.session_id, "workoutExerciseId": before.exercises[0].id,
        "setId": null, "reps": 8, "weightG": 80_000 });
    gym::gym_set_save(&store, &now, req(set)).await.unwrap();
    workouts::session_finish(&store, &later(&now, 5), req(finish(before.session_id))).await.unwrap();

    let now = later(&now, 60);
    let workout = two(&store, &now).await;
    let suggested = &workout.exercises[0];
    assert_eq!((suggested.suggested_reps, suggested.suggested_weight_g), (Some(8), Some(80_000)));
    done(&store, &now, &workout, 0, 1).await;
    let workout = done(&store, &now, &workout, 1, 1).await;
    let done =
        workouts::session_finish(&store, &later(&now, 5), req(finish(workout.session_id))).await.unwrap();

    let now = later(&now, 60);
    let exercise = |n: usize| req(json!({ "id": all[n].id }));
    let known = gym::exercise_history(&store, &now, exercise(0)).await.unwrap();
    assert_eq!((known.points.len(), known.points[0].top_reps), (1, 8));
    let unknown = gym::exercise_history(&store, &now, exercise(1)).await.unwrap();
    assert_eq!((unknown.heaviest, unknown.most_reps, unknown.points.len()), (None, None, 0));
    let period = req(json!({ "period": "WEEK" }));
    let strength = progress::analytics_get(&store, &now, period).await.unwrap().strength;
    assert_eq!(strength.iter().map(|one| one.exercise.id).collect::<Vec<_>>(), [all[0].id]);
    // They are sets all the same.
    let week = training::training_get(&store, &now).await.unwrap().gym_weeks.pop().unwrap();
    assert_eq!((week.sets, week.sets_without_weight, week.lifted_g), (3, 2, Some(640_000)));

    let ready = ready::gym_suggest(&store, &now, req(json!({}))).await;
    assert!(ready.is_ok(), "{ready:?}");
    // The coach could only guess what happened.
    let view = coach::coach_get(&store, &now).await.unwrap();
    assert_eq!(view.workouts.iter().map(|one| one.session_id).collect::<Vec<_>>(), [before.session_id]);
    let ask = json!({ "sessionId": workout.session_id, "language": "VI" });
    let review = coach::coach_review_get(&store, &now, req(ask.clone())).await;
    assert_eq!(refusal(review), "workout/noDetails");

    // The numbers can be added later, and then they count.
    let first = &done.gym.unwrap().exercises[0];
    let told = json!({ "sessionId": workout.session_id, "workoutExerciseId": first.id, "setId": first.sets[0].id,
        "reps": 9, "weightG": 82_500 });
    gym::gym_set_save(&store, &now, req(told)).await.unwrap();
    let known = gym::exercise_history(&store, &now, exercise(0)).await.unwrap();
    assert_eq!(known.heaviest.unwrap().weight_g, Some(82_500));
    let sent = coach::coach_review_get(&store, &now, req(ask)).await.unwrap().sent;
    assert_eq!(sent.exercises.len(), 1, "the other exercise was done, so it is not told as left out");
}

/// A phone with 0.13.0: one finished workout and an open one in the middle of a rest.
#[tokio::test]
async fn an_older_database_keeps_its_sets_and_its_open_workout() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join(format!("account-{}.db", common::ACCOUNT));
    let mut db =
        sqlx::SqliteConnection::connect(&format!("sqlite://{}?mode=rwc", path.display())).await.unwrap();
    let mut older = sqlx::migrate::Migrator::new(std::path::Path::new("migrations")).await.unwrap();
    older.migrations.to_mut().retain(|migration| migration.version < 14);
    older.run(&mut db).await.unwrap();
    let now = morning();
    let ids: Vec<Uuid> = (1..=6).map(Uuid::from_u128).collect();
    for (n, status) in [(0, "COMPLETED"), (1, "RECORDING")] {
        let (begin, is_done) = (now.wall_ms - 3_600_000 * (2 - n as i64), n == 0);
        sqlx::query(
            "INSERT INTO activity_sessions (id, activity_type, source, status, started_at_ms, ended_at_ms,
               utc_offset_minutes, local_date, active_ms, created_at_ms, updated_at_ms)
             VALUES (?1, 'GYM', 'GYM', ?2, ?3, ?4, 420, '2027-01-04', ?5, 7, 7)",
        )
        .bind(ids[n].to_string())
        .bind(status)
        .bind(begin)
        .bind(is_done.then_some(begin + 1_800_000))
        .bind(is_done.then_some(1_800_000))
        .execute(&mut db)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO workout_exercises VALUES (?1, ?2, (SELECT id FROM exercises ORDER BY id LIMIT 1), 0, 3, 8, 90)",
        )
        .bind(ids[n + 2].to_string())
        .bind(ids[n].to_string())
        .execute(&mut db)
        .await
        .unwrap();
        sqlx::query("INSERT INTO workout_sets VALUES (?1, ?2, 0, 8, 80000, ?3)")
            .bind(ids[n + 4].to_string())
            .bind(ids[n + 2].to_string())
            .bind(begin + 60_000)
            .execute(&mut db)
            .await
            .unwrap();
    }
    sqlx::query("INSERT INTO open_timers VALUES (?1, 1, 0, 0, ?2, ?3, 3, 0, ?4)")
        .bind(ids[1].to_string())
        .bind(now.wall_ms - 3_600_000)
        .bind(i64::try_from(now.mono_ms).unwrap() - 3_600_000)
        .bind(now.wall_ms + 30_000)
        .execute(&mut db)
        .await
        .unwrap();
    db.close().await.unwrap();

    let store = storage(&dir).await;
    let open = session_current(&store, &now).await.unwrap().unwrap();
    let gym = open.gym.unwrap();
    assert_eq!((open.active_ms, rest(&now, &gym), gym.session_type), (3_600_000, Some(30), None));
    let set = &gym.exercises[0].sets[0];
    assert_eq!((set.id, set.reps, set.weight_g), (ids[5], Some(8), Some(80_000)));
    // It goes on as before.
    let more = json!({ "sessionId": ids[1], "workoutExerciseId": ids[3], "setId": null, "reps": 7, "weightG": null });
    assert_eq!(gym::gym_set_save(&store, &now, req(more)).await.unwrap().exercises[0].sets.len(), 2);
    let old = fitness_mobile_core::activities::activity_get(&store, &now, req(json!({ "id": ids[0] })))
        .await
        .unwrap();
    assert_eq!((old.activity.session_type, old.quick_log), (None, None));
    let set = &old.gym.unwrap().exercises[0].sets[0];
    assert_eq!((set.reps, set.weight_g), (Some(8), Some(80_000)));
    let broken: Vec<(String,)> = sqlx::query_as("SELECT \"table\" FROM pragma_foreign_key_check")
        .fetch_all(store.reader())
        .await
        .unwrap();
    assert!(broken.is_empty(), "{broken:?}");
    // A weight alone says nothing.
    let alone = "UPDATE workout_sets SET reps = NULL WHERE weight_g IS NOT NULL";
    assert!(sqlx::query(alone).execute(store.writer()).await.is_err());
}
