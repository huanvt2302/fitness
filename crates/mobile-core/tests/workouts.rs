#![allow(clippy::unwrap_used, clippy::expect_used)]
mod common;

use common::{HOME, at, later, refusal, req, storage};
use fitness_contracts::{ActiveSession, EditScope, Exercise, GymWorkout, RunState};
use fitness_domain::{ActivityType, DataSource, NewActivity};
use fitness_mobile_core::{
    Now, Storage,
    activities::{activity_create, activity_delete, activity_get, activity_update},
    gym, workouts,
};
use serde_json::{Value, json};
use tempfile::TempDir;
use uuid::Uuid;

async fn timer(store: &Storage, now: &Now) -> ActiveSession {
    let request =
        json!({ "activityType": "SWIMMING", "title": null, "occurrence": null, "utcOffsetMinutes": 420 });
    workouts::timer_start(store, now, req(request)).await.unwrap()
}

fn session(id: Uuid) -> Value {
    json!({ "sessionId": id })
}

fn finish(id: Uuid, active_ms: Option<i64>) -> Value {
    json!({ "sessionId": id, "title": null, "notes": "Good", "activeMs": active_ms, "distanceM": null })
}

#[tokio::test]
async fn a_timer_measures_without_its_pauses_and_survives_the_end_of_the_app() {
    let dir = TempDir::new().unwrap();
    let store = storage(&dir).await;
    let start = at("2027-01-04T07:00", HOME);
    let id = timer(&store, &start).await.session_id;
    let now = later(&start, 20);
    let paused = workouts::session_pause(&store, &now, req(session(id))).await.unwrap();
    assert_eq!((paused.state, paused.active_ms), (RunState::Paused, 20 * 60_000));
    // Pressing it twice changes nothing.
    let now = later(&now, 10);
    workouts::session_pause(&store, &now, req(session(id))).await.unwrap();
    workouts::session_resume(&store, &now, req(session(id))).await.unwrap();
    store.close().await;
    drop(store);

    let store = storage(&dir).await;
    let now = later(&now, 5);
    let open = workouts::session_current(&store, &now).await.unwrap().unwrap();
    assert_eq!((open.active_ms, open.time_uncertain), (25 * 60_000, false));
    let done = workouts::session_finish(&store, &now, req(finish(id, None))).await.unwrap();
    assert_eq!(done.activity.active_ms, 25 * 60_000);
    assert_eq!(done.activity.ended_at_ms - done.activity.started_at_ms, 35 * 60_000);
    assert_eq!(done.edit, EditScope::All);
    assert_eq!(workouts::session_current(&store, &now).await.unwrap(), None);
    // The answer was lost and the request is repeated.
    assert_eq!(workouts::session_finish(&store, &now, req(finish(id, None))).await.unwrap(), done);
}

#[tokio::test]
async fn a_restart_of_the_phone_is_told_and_can_be_corrected() {
    let dir = TempDir::new().unwrap();
    let store = storage(&dir).await;
    let start = at("2027-01-04T07:00", HOME);
    let id = timer(&store, &start).await.session_id;
    let restarted = Now { mono_ms: 5_000, boot_count: 4, ..later(&start, 40) };
    let open = workouts::session_current(&store, &restarted).await.unwrap().unwrap();
    assert_eq!((open.active_ms, open.time_uncertain), (40 * 60_000, true));
    let done =
        workouts::session_finish(&store, &restarted, req(finish(id, Some(30 * 60_000)))).await.unwrap();
    assert_eq!(done.activity.active_ms, 30 * 60_000);
}

#[tokio::test]
async fn only_one_activity_is_open_and_a_discarded_one_leaves_nothing() {
    let dir = TempDir::new().unwrap();
    let store = storage(&dir).await;
    let now = at("2027-01-04T07:00", HOME);
    let id = timer(&store, &now).await.session_id;
    let gym = json!({ "routineId": null, "occurrence": null, "utcOffsetMinutes": 420 });
    assert_eq!(refusal(workouts::gym_start(&store, &now, req(gym)).await), "activity/open");
    workouts::session_discard(&store, &now, req(session(id))).await.unwrap();
    assert_eq!(refusal(workouts::session_discard(&store, &now, req(session(id))).await), "not found");
    assert_eq!(refusal(workouts::session_finish(&store, &now, req(finish(id, None))).await), "not found");
    timer(&store, &now).await;
}

fn entry(now: &Now) -> Value {
    json!({ "activityType": "RUNNING", "title": "Morning", "startedAtMs": now.wall_ms - 3_600_000,
        "endedAtMs": now.wall_ms, "utcOffsetMinutes": 420, "activeMs": 3_000_000, "distanceM": 10_000.0,
        "notes": null, "occurrence": null })
}

#[tokio::test]
async fn an_entry_can_be_read_changed_and_deleted() {
    let dir = TempDir::new().unwrap();
    let store = storage(&dir).await;
    let now = at("2027-01-04T07:00", HOME);
    let saved = activity_create(&store, &now, req(entry(&now))).await.unwrap();
    let id = json!({ "id": saved.id });
    let detail = activity_get(&store, &now, req(id.clone())).await.unwrap();
    assert_eq!((detail.pace_s_per_km, detail.can_delete, detail.edit), (Some(300), true, EditScope::All));
    let update = json!({ "id": saved.id, "activityType": "WALKING", "title": " ",
        "startedAtMs": saved.started_at_ms, "utcOffsetMinutes": 420, "activeMs": 1_800_000,
        "distanceM": null, "notes": "Rain" });
    let changed = activity_update(&store, &now, req(update)).await.unwrap().activity;
    assert_eq!((changed.active_ms, changed.distance_m, changed.title), (1_800_000, None, None));
    // The pause of 10 minutes stays.
    assert_eq!(changed.ended_at_ms - changed.started_at_ms, 2_400_000);
    activity_delete(&store, &now, req(id.clone())).await.unwrap();
    assert_eq!(refusal(activity_get(&store, &now, req(id)).await), "not found");
}

#[tokio::test]
async fn measured_and_imported_values_are_locked() {
    let dir = TempDir::new().unwrap();
    let store = storage(&dir).await;
    let now = at("2027-01-04T07:00", HOME);
    for (source, scope, title_is_free) in
        [(DataSource::Gps, EditScope::Words, true), (DataSource::HealthConnect, EditScope::Notes, false)]
    {
        let new = NewActivity {
            activity_type: ActivityType::Running,
            source,
            title: Some("Run".into()),
            started_at_ms: now.wall_ms - 3_600_000,
            ended_at_ms: now.wall_ms,
            utc_offset_minutes: 420,
            active_ms: 3_000_000,
            distance_m: Some(5_000.0),
            avg_heart_rate_bpm: None,
            notes: None,
        };
        let old = store.create_activity(new, now.wall_ms).await.unwrap();
        let update = |title: &str, active_ms: i64| {
            req(json!({ "id": old.id, "activityType": "RUNNING", "title": title,
                "startedAtMs": old.started_at_ms, "utcOffsetMinutes": 420, "activeMs": active_ms,
                "distanceM": 5_000.0, "notes": "Mine" }))
        };
        let changed = activity_update(&store, &now, update("Run", 3_000_000)).await.unwrap();
        assert_eq!((changed.edit, changed.activity.notes.as_deref()), (scope, Some("Mine")));
        assert_eq!(refusal(activity_update(&store, &now, update("Run", 3_000_001)).await), "source/locked");
        assert_eq!(activity_update(&store, &now, update("New", 3_000_000)).await.is_ok(), title_is_free);
        let deleted = activity_delete(&store, &now, req(json!({ "id": old.id }))).await;
        assert_eq!(deleted.is_ok(), source == DataSource::Gps);
    }
}

async fn save_set(
    store: &Storage,
    now: &Now,
    workout: &GymWorkout,
    reps: u32,
    weight_g: Option<i64>,
) -> GymWorkout {
    let request = json!({ "sessionId": workout.session_id, "workoutExerciseId": workout.exercises[0].id,
        "setId": null, "reps": reps, "weightG": weight_g });
    gym::gym_set_save(store, now, req(request)).await.unwrap()
}

async fn routine(store: &Storage, now: &Now, exercise: &Exercise) -> Uuid {
    let request = json!({ "id": null, "name": "Push", "exercises": [
        { "exerciseId": exercise.id, "targetSets": 3, "targetReps": 8, "restSeconds": 120 }] });
    gym::routine_save(store, now, req(request)).await.unwrap().id
}

async fn start_gym(store: &Storage, now: &Now, routine: Uuid) -> GymWorkout {
    let request = json!({ "routineId": routine, "occurrence": null, "utcOffsetMinutes": 420 });
    workouts::gym_start(store, now, req(request)).await.unwrap().gym.unwrap()
}

#[tokio::test]
async fn a_gym_workout_from_a_routine_to_its_records() {
    let dir = TempDir::new().unwrap();
    let store = storage(&dir).await;
    let now = at("2027-01-04T07:00", HOME);
    let bench = gym::exercise_list(&store, &now).await.unwrap().remove(0);
    assert_eq!((bench.name.as_str(), bench.is_custom), ("barbell-bench-press", false));
    let push = routine(&store, &now, &bench).await;

    let first = start_gym(&store, &now, push).await;
    assert_eq!((first.exercises[0].suggested_reps, first.exercises[0].suggested_weight_g), (Some(8), None));
    let one = save_set(&store, &now, &first, 8, Some(60_000)).await;
    assert_eq!(one.rest_ends_at_ms, Some(now.wall_ms + 120_000));
    assert_eq!(one.exercises[0].suggested_weight_g, Some(60_000));
    save_set(&store, &now, &first, 6, Some(70_000)).await;
    let now = later(&now, 30);
    let done = workouts::session_finish(&store, &now, req(finish(first.session_id, None))).await.unwrap();
    assert_eq!(done.edit, EditScope::Gym);
    assert_eq!(done.activity.title, None);

    // Next time the sets of last time are suggested, one after the other.
    let now = later(&now, 24 * 60);
    let second = start_gym(&store, &now, push).await;
    assert_eq!(second.exercises[0].suggested_weight_g, Some(60_000));
    let second = save_set(&store, &now, &second, 9, Some(60_000)).await;
    assert_eq!(second.exercises[0].suggested_weight_g, Some(70_000));
    let now = later(&now, 30);
    workouts::session_finish(&store, &now, req(finish(second.session_id, None))).await.unwrap();

    let history = gym::exercise_history(&store, &now, req(json!({ "id": bench.id }))).await.unwrap();
    assert_eq!(history.heaviest.unwrap().session_id, first.session_id);
    // Only sets without a weight compete for the most repetitions.
    assert_eq!(history.most_reps, None);
    let points: Vec<_> = history.points.iter().map(|p| (p.sets, p.top_weight_g)).collect();
    assert_eq!(points, [(2, Some(70_000)), (1, Some(60_000))]);

    // A finished workout can be corrected, and no rest begins.
    let corrected = save_set(&store, &now, &second, 5, None).await;
    assert_eq!((corrected.is_open, corrected.rest_ends_at_ms), (false, None));
    let history = gym::exercise_history(&store, &now, req(json!({ "id": bench.id }))).await.unwrap();
    let most = history.most_reps.unwrap();
    assert_eq!((most.session_id, most.reps, most.weight_g), (second.session_id, 5, None));
    let set = corrected.exercises[0].sets[0].id;
    let left =
        gym::gym_set_delete(&store, &now, req(json!({ "sessionId": second.session_id, "setId": set }))).await;
    assert_eq!(left.unwrap().exercises[0].sets.len(), 1);
}

#[tokio::test]
async fn rest_empty_exercises_and_archiving() {
    let dir = TempDir::new().unwrap();
    let store = storage(&dir).await;
    let now = at("2027-01-04T07:00", HOME);
    let own = json!({ "id": null, "name": " Sled ", "muscleGroup": "LEGS" });
    let own = gym::exercise_save(&store, &now, req(own)).await.unwrap();
    assert_eq!((own.name.as_str(), own.is_custom), ("Sled", true));
    let legs = routine(&store, &now, &own).await;
    let workout = start_gym(&store, &now, legs).await;
    let rest = |seconds: u32| req(json!({ "sessionId": workout.session_id, "seconds": seconds }));
    let resting = gym::gym_rest(&store, &now, rest(60)).await.unwrap();
    assert_eq!(resting.rest_ends_at_ms, Some(now.wall_ms + 60_000));
    assert_eq!(gym::gym_rest(&store, &now, rest(0)).await.unwrap().rest_ends_at_ms, None);
    assert_eq!(refusal(gym::gym_rest(&store, &now, rest(901)).await), "seconds/outOfRange");
    let with_distance = json!({ "sessionId": workout.session_id, "title": null, "notes": null,
        "activeMs": null, "distanceM": 5.0 });
    assert_eq!(
        refusal(workouts::session_finish(&store, &now, req(with_distance)).await),
        "distanceM/invalid"
    );
    let now = later(&now, 5);
    let done = workouts::session_finish(&store, &now, req(finish(workout.session_id, None))).await.unwrap();
    assert!(done.gym.unwrap().exercises.is_empty());

    let id = json!({ "id": own.id });
    gym::exercise_archive(&store, &now, req(id.clone())).await.unwrap();
    assert!(!gym::exercise_list(&store, &now).await.unwrap().iter().any(|e| e.id == own.id));
    assert_eq!(gym::exercise_history(&store, &now, req(id)).await.unwrap().exercise.name, "Sled");
    // A built-in one stays.
    let bench = gym::exercise_list(&store, &now).await.unwrap()[0].id;
    assert_eq!(refusal(gym::exercise_archive(&store, &now, req(json!({ "id": bench }))).await), "not found");
    gym::routine_archive(&store, &now, req(json!({ "id": legs }))).await.unwrap();
    assert!(gym::routine_list(&store, &now).await.unwrap().is_empty());
}

#[tokio::test]
async fn wrong_gym_values_are_refused() {
    let dir = TempDir::new().unwrap();
    let store = storage(&dir).await;
    let now = at("2027-01-04T07:00", HOME);
    let bench = gym::exercise_list(&store, &now).await.unwrap().remove(0);
    let push = routine(&store, &now, &bench).await;
    let workout = start_gym(&store, &now, push).await;
    let place = workout.exercises[0].id;
    for (reps, weight, expected) in [
        (0, None, "reps/outOfRange"),
        (1001, None, "reps/outOfRange"),
        (5, Some(0), "weightG/outOfRange"),
        (5, Some(1_000_001), "weightG/outOfRange"),
    ] {
        let request = json!({ "sessionId": workout.session_id, "workoutExerciseId": place, "setId": null,
            "reps": reps, "weightG": weight });
        assert_eq!(refusal(gym::gym_set_save(&store, &now, req(request)).await), expected);
    }
    let empty = json!({ "id": null, "name": "Empty", "exercises": [] });
    assert_eq!(refusal(gym::routine_save(&store, &now, req(empty)).await), "exercises/required");
    let add = json!({ "sessionId": workout.session_id, "exerciseId": bench.id });
    for _ in 1..30 {
        gym::gym_exercise_add(&store, &now, req(add.clone())).await.unwrap();
    }
    assert_eq!(refusal(gym::gym_exercise_add(&store, &now, req(add)).await), "exercises/limit");
    let remove = json!({ "sessionId": workout.session_id, "workoutExerciseId": place });
    let left = gym::gym_exercise_remove(&store, &now, req(remove)).await.unwrap();
    assert_eq!(left.exercises.len(), 29);
}
