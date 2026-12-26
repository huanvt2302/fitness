//! Workouts that can start at once (F31).
#![allow(clippy::unwrap_used, clippy::expect_used)]
mod common;

use common::{HOME, at, later, plain, refusal, req, storage};
use fitness_contracts::*;
use fitness_mobile_core::{
    Now, Storage,
    coach::coach_save_plan,
    gym::{exercise_list, gym_exercise_add, gym_set_save, routine_list, routine_save},
    personal::personal_save,
    plans::{plan_get, schedule_save},
    ready::gym_suggest,
    workouts::{gym_start, session_finish},
};
use serde_json::{Value, json};
use tempfile::TempDir;
use uuid::Uuid;

/// A Monday.
fn monday() -> Now {
    at("2027-01-04T07:00", HOME)
}

async fn told(storage: &Storage, weekdays: Value) {
    let profile = json!({ "sex": null, "age": 36, "heightCm": 171, "weightG": 65_500, "level": "INTERMEDIATE",
        "goals": ["MUSCLE"], "muscles": [], "activities": [], "equipment": "GYM", "minutes": 45,
        "weekdays": weekdays, "workoutTime": null, "reminderMinutes": null });
    let request = json!({ "profile": profile, "step": "RESULT", "isFinished": true });
    personal_save(storage, &monday(), req(request)).await.unwrap();
}

async fn suggest(storage: &Storage, now: &Now) -> GymSuggestion {
    gym_suggest(storage, now, req(json!({ "occurrence": null }))).await.unwrap()
}

fn kinds(suggestion: &GymSuggestion) -> Vec<DayKind> {
    suggestion.workouts.iter().filter_map(|workout| workout.kind).collect()
}

fn names(workout: &ReadyWorkout) -> Vec<&str> {
    workout.exercises.iter().map(|row| row.exercise.name.as_str()).collect()
}

fn targets(workout: &ReadyWorkout) -> Vec<Value> {
    let rows = workout.exercises.iter().map(|row| {
        json!({ "exerciseId": row.exercise.id, "targetSets": row.target_sets, "targetReps": row.target_reps,
            "restSeconds": row.rest_seconds })
    });
    rows.collect()
}

fn begin(ready: &ReadyWorkout, occurrence: &Option<OccurrenceRef>, exercises: &[Value]) -> GymStartRequest {
    req(json!({ "routineId": ready.routine_id, "occurrence": occurrence, "utcOffsetMinutes": 420,
        "exercises": exercises, "title": "Made for me" }))
}

/// One set of each exercise, and the end.
async fn do_all(storage: &Storage, now: &Now, open: &ActiveSession) {
    for row in &open.gym.as_ref().unwrap().exercises {
        let set = json!({ "sessionId": open.session_id, "workoutExerciseId": row.id, "setId": null, "reps": 8,
            "weightG": 40_000 });
        gym_set_save(storage, now, req(set)).await.unwrap();
    }
    let end = json!({ "sessionId": open.session_id, "title": open.title, "notes": null, "activeMs": null,
        "distanceM": null });
    session_finish(storage, &later(now, 40), req(end)).await.unwrap();
}

#[tokio::test]
async fn a_new_person_gets_a_whole_workout_that_changes_with_their_values() {
    let dir = TempDir::new().unwrap();
    let store = storage(&dir).await;
    let first = suggest(&store, &monday()).await;
    assert_eq!((first.program, &first.occurrence, &first.title), (Some(ProgramKey::Start), &None, &None));
    assert_eq!(kinds(&first), [DayKind::FullA, DayKind::FullB]);
    assert_eq!(names(&first.workouts[0])[0], "bodyweight-squat", "nothing is known about equipment");
    let row = &first.workouts[0].exercises[0];
    assert_eq!((row.target_sets, row.target_reps, row.weight_g), (Some(3), Some(10), None));

    told(&store, json!([1, 4])).await;
    let told = suggest(&store, &monday()).await;
    assert_eq!(told.program, Some(ProgramKey::Build));
    assert_eq!(kinds(&told), [DayKind::FullA, DayKind::FullB, DayKind::Upper, DayKind::Lower]);
    assert_eq!(names(&told.workouts[0])[..2], ["back-squat", "barbell-bench-press"]);
    assert!(routine_list(&store, &monday()).await.unwrap().is_empty(), "looking saves nothing");
}

#[tokio::test]
async fn it_starts_as_it_was_changed_and_the_other_day_comes_next() {
    let dir = TempDir::new().unwrap();
    let store = storage(&dir).await;
    told(&store, json!([1, 4])).await;
    let ready = suggest(&store, &monday()).await.workouts.remove(0);
    let mut changed = targets(&ready);
    changed.remove(1);
    changed[0]["targetSets"] = json!(5);
    let open = gym_start(&store, &monday(), begin(&ready, &None, &changed)).await.unwrap();
    assert_eq!(open.title.as_deref(), Some("Made for me"));
    let rows = &open.gym.as_ref().unwrap().exercises;
    assert_eq!(rows.len(), ready.exercises.len() - 1);
    assert_eq!((rows[0].target_sets, rows[0].suggested_reps), (Some(5), Some(10)));
    do_all(&store, &monday(), &open).await;

    let next = suggest(&store, &later(&monday(), 24 * 60)).await;
    assert_eq!(kinds(&next)[..2], [DayKind::FullB, DayKind::FullA]);
    assert_eq!(next.workouts[1].exercises[0].weight_g, Some(40_000), "from the last time");
}

#[tokio::test]
async fn the_plan_comes_before_the_rules() {
    let dir = TempDir::new().unwrap();
    let store = storage(&dir).await;
    told(&store, json!([1, 4])).await;
    let day = |name: &str, exercise: &str| {
        json!({ "weekday": 1, "name": name, "focus": "", "exercises": [
            { "exercise": exercise, "sets": 3, "reps": 8, "restSeconds": 90 }] })
    };
    let plan = json!({ "startDate": "2027-01-04", "localTime": "18:00", "weeks": 4,
        "draft": { "summary": "", "progression": "", "days": [day("A", "back-squat"), day("B", "deadlift")] } });
    coach_save_plan(&store, &monday(), req(plan)).await.unwrap();
    let titles = |suggestion: &GymSuggestion| -> Vec<String> {
        suggestion.workouts.iter().map(|workout| workout.name.clone().unwrap()).collect()
    };

    let today = suggest(&store, &monday()).await;
    assert_eq!(
        (titles(&today), today.title.as_deref(), today.program),
        (vec!["A".into(), "B".into()], Some("A"), None)
    );
    assert_eq!(today.occurrence.as_ref().unwrap().original_date, "2027-01-04");
    let ready = &today.workouts[0];
    let open = gym_start(&store, &monday(), begin(ready, &today.occurrence, &targets(ready))).await.unwrap();
    assert_eq!(open.title.as_deref(), Some("A"));
    do_all(&store, &monday(), &open).await;
    let week = json!({ "fromDate": "2027-01-04", "toDate": "2027-01-04" });
    let week = plan_get(&store, &later(&monday(), 60), req(week)).await.unwrap();
    assert_eq!(week.days[0].workouts[0].status, OccurrenceStatus::Done);

    // No workout on this day: the day that was not done yet.
    let tuesday = suggest(&store, &later(&monday(), 24 * 60)).await;
    assert_eq!((titles(&tuesday), &tuesday.occurrence), (vec!["B".into(), "A".into()], &None));
    // The plan is over.
    let over = suggest(&store, &at("2027-03-01T07:00", HOME)).await;
    assert!(over.workouts.iter().all(|workout| workout.routine_id.is_none()));
}

async fn schedule(store: &Storage, routine: Option<Uuid>) {
    let request = json!({ "id": null, "title": "Evening", "activityType": "GYM", "routineId": routine,
        "isRestDay": false, "startDate": "2027-01-04", "endDate": null, "localTime": "18:00", "weekdays": [],
        "plannedMinutes": null, "reminderMinutesBefore": null });
    schedule_save(store, &monday(), req(request)).await.unwrap();
}

#[tokio::test]
async fn an_own_plan_without_exercises_gets_some() {
    let dir = TempDir::new().unwrap();
    let store = storage(&dir).await;
    schedule(&store, None).await;
    let ready = suggest(&store, &monday()).await;
    assert_eq!((ready.title.as_deref(), kinds(&ready).len()), (Some("Evening"), 2));
    let request = json!({ "occurrence": ready.occurrence });
    let asked = gym_suggest(&store, &at("2027-01-06T07:00", HOME), req(request)).await.unwrap();
    assert_eq!((asked.occurrence, asked.title), (ready.occurrence, ready.title), "also on another day");
    let wrong = json!({ "occurrence": { "scheduleId": Uuid::nil(), "originalDate": "2027-01-04" } });
    assert_eq!(refusal(gym_suggest(&store, &monday(), req(wrong)).await), "not found");
}

#[tokio::test]
async fn an_own_routine_of_today_comes_first() {
    let dir = TempDir::new().unwrap();
    let store = storage(&dir).await;
    let bench = exercise_list(&store, &monday()).await.unwrap().remove(0);
    let routine = json!({ "id": null, "name": "Mine", "exercises": [plain(bench.id)] });
    let routine = routine_save(&store, &monday(), req(routine)).await.unwrap().id;
    schedule(&store, Some(routine)).await;
    let ready = suggest(&store, &monday()).await;
    assert_eq!((ready.workouts[0].routine_id, ready.workouts.len()), (Some(routine), 3));
    assert_eq!(ready.workouts[0].exercises[0].target_sets, None);
}

#[tokio::test]
async fn wrong_exercises_start_nothing() {
    let dir = TempDir::new().unwrap();
    let store = storage(&dir).await;
    let ready = suggest(&store, &monday()).await.workouts.remove(0);
    let row = |field: &str, value: Value| {
        let mut row = targets(&ready)[0].clone();
        row[field] = value;
        vec![row]
    };
    for (rows, expected) in [
        (row("targetSets", json!(21)), "targetSets/outOfRange"),
        (row("restSeconds", json!(901)), "restSeconds/outOfRange"),
        (row("exerciseId", json!(Uuid::nil())), "not found"),
        (vec![targets(&ready)[0].clone(); 31], "exercises/limit"),
    ] {
        assert_eq!(refusal(gym_start(&store, &monday(), begin(&ready, &None, &rows)).await), expected);
    }
    // Nothing is left open, and an empty workout can be filled at once.
    let open = gym_start(&store, &monday(), begin(&ready, &None, &[])).await.unwrap();
    let fill = json!({ "sessionId": open.session_id, "exercises": targets(&ready) });
    let filled = gym_exercise_add(&store, &monday(), req(fill)).await.unwrap();
    let added: Vec<_> = filled.exercises.iter().map(|row| (row.exercise.id, row.target_sets)).collect();
    assert_eq!(
        added,
        ready.exercises.iter().map(|row| (row.exercise.id, row.target_sets)).collect::<Vec<_>>()
    );
}
