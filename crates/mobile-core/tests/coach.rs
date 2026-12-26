#![allow(clippy::unwrap_used, clippy::expect_used)]
mod common;

use common::{
    HOME, Phone, at,
    fake::Fault,
    later, refusal, req,
    transfer::{data, export, open, restore, sql},
};
use fitness_contracts::*;
use fitness_mobile_core::{
    CoreError, MobileCore, Now, Storage, coach,
    coach::{coach_agree, coach_end_plan, coach_get, coach_review_get, coach_review_use, coach_save_plan},
    gym::{exercise_list, exercise_save, gym_exercise_add, gym_set_save, routine_archive, routine_list},
    plans::{plan_get, schedule_get, schedule_save},
    workouts::{gym_start, session_finish},
};
use serde_json::{Value, json};
use uuid::Uuid;

/// A Monday.
fn monday() -> Now {
    at("2027-01-04T07:00", HOME)
}

fn profile() -> Value {
    json!({ "heightCm": 171, "weightG": 65_500, "goal": "MUSCLE", "level": "BEGINNER", "equipment": "GYM",
        "minutes": 45, "weekdays": [1, 4] })
}

fn exercise(key: &str) -> Value {
    json!({ "exercise": key, "sets": 3, "reps": 8, "restSeconds": 90 })
}

fn draft() -> Value {
    let day = |weekday: u8, name: &str, keys: [&str; 2]| json!({ "weekday": weekday, "name": name, "focus": "Full body", "exercises": keys.map(exercise) });
    json!({ "summary": "Light.", "progression": "Slowly.",
        "days": [day(1, "Day A", ["back-squat", "push-up"]), day(4, "Day B", ["deadlift", "lunge"])] })
}

fn review(weight_g: i64) -> Value {
    json!({ "summary": "Good.", "wentWell": ["All sets"], "toImprove": [], "changes": [
        { "exercise": "back-squat", "sets": 4, "reps": 8, "restSeconds": 120, "weightG": weight_g, "reason": "Up" }] })
}

async fn agree(storage: &Storage) {
    let view =
        coach_agree(storage, &monday(), req(json!({ "service": "Google", "afterEachWorkout": true }))).await;
    assert_eq!(view.unwrap().agreement.unwrap().service, "Google");
}

fn ask() -> CoachAskPlanRequest {
    req(json!({ "profile": profile(), "language": "VI" }))
}

fn save(start: &str, weeks: u32) -> CoachSavePlanRequest {
    req(json!({ "draft": draft(), "startDate": start, "localTime": "18:00", "weeks": weeks }))
}

/// A phone with an agreement and a saved plan that begins on this Monday.
async fn planned() -> (Phone, MobileCore, CoachView) {
    let (phone, core) = Phone::signed_in().await;
    let storage = &core.account().unwrap().storage;
    agree(storage).await;
    phone.server.reply("POST /ai/plan", 200, draft());
    let answer = core.coach_ask_plan(&monday(), ask()).await.unwrap();
    assert_eq!(answer.days.len(), 2);
    let view = coach_save_plan(storage, &monday(), save("2027-01-04", 4)).await.unwrap();
    (phone, core, view)
}

async fn start(storage: &Storage, now: &Now, routine: Uuid) -> GymWorkout {
    let request = json!({ "routineId": routine, "occurrence": null, "utcOffsetMinutes": 420 });
    gym_start(storage, now, req(request)).await.unwrap().gym.unwrap()
}

async fn set(
    storage: &Storage,
    now: &Now,
    workout: &GymWorkout,
    place: usize,
    weight: Option<i64>,
) -> GymWorkout {
    let request = json!({ "sessionId": workout.session_id, "workoutExerciseId": workout.exercises[place].id,
        "setId": null, "reps": 8, "weightG": weight });
    gym_set_save(storage, now, req(request)).await.unwrap()
}

async fn finish(storage: &Storage, now: &Now, session: Uuid) {
    let request = json!({ "sessionId": session, "title": null, "notes": "private words", "activeMs": null,
        "distanceM": null });
    session_finish(storage, now, req(request)).await.unwrap();
}

fn about(session: Uuid) -> CoachAskReviewRequest {
    req(json!({ "sessionId": session, "language": "EN" }))
}

#[tokio::test]
async fn nothing_is_sent_without_an_agreement() {
    let (phone, core) = Phone::signed_in().await;
    let storage = &core.account().unwrap().storage;
    let now = monday();
    assert_eq!(refusal(core.coach_ask_plan(&now, ask()).await), "coach/notAgreed");
    assert_eq!(refusal(core.coach_review_ask(&now, about(Uuid::nil())).await), "coach/notAgreed");
    agree(storage).await;
    let view = coach::coach_withdraw(storage, &now).await.unwrap();
    assert_eq!(view.agreement, None);
    assert_eq!(refusal(core.coach_ask_plan(&now, ask()).await), "coach/notAgreed");
    agree(storage).await;
    let mut wrong = ask();
    wrong.profile.height_cm = 40;
    assert_eq!(refusal(core.coach_ask_plan(&now, wrong).await), "heightCm/outOfRange");
    assert!(phone.server.seen("POST /ai").is_empty());

    // Another service since then: the old agreement ends.
    phone.server.fault("POST /ai/plan", Fault::Problem(409, "CONFLICT", "ai", "serviceChanged"));
    let refused: IpcError = core.coach_ask_plan(&now, ask()).await.unwrap_err().into();
    assert_eq!(refused.fields[0].reason, "serviceChanged");
    let view = coach_get(storage, &now).await.unwrap();
    assert_eq!(view.agreement, None);
    assert_eq!(view.profile.unwrap().height_cm, 171, "what was entered stays");
}

#[tokio::test]
async fn a_plan_request_holds_only_the_shown_values() {
    let (phone, core, _) = planned().await;
    let seen = phone.server.seen("POST /ai/plan");
    assert_eq!(seen[0].body, json!({ "service": "Google", "language": "VI", "profile": profile() }));
    let useless = json!({ "summary": "x", "progression": "", "days": [] });
    phone.server.reply("POST /ai/plan", 200, useless);
    let result = core.coach_ask_plan(&monday(), ask()).await;
    assert!(matches!(result, Err(CoreError::Unavailable("ai", "badAnswer"))));
    phone.server.cut().await;
    assert!(core.coach_ask_plan(&monday(), ask()).await.unwrap_err().is_offline());
}

#[tokio::test]
async fn a_saved_plan_is_an_ordinary_plan() {
    let (_phone, core, view) = planned().await;
    let (storage, now) = (&core.account().unwrap().storage, monday());
    let plan = view.plan.unwrap();
    assert_eq!((plan.start_date.as_str(), plan.end_date.as_str()), ("2027-01-04", "2027-01-31"));
    assert_eq!(plan.days.iter().map(|d| d.weekday).collect::<Vec<_>>(), [1, 4]);
    let week = json!({ "fromDate": "2027-01-04", "toDate": "2027-01-10" });
    let week = plan_get(storage, &now, req(week)).await.unwrap();
    let titles: Vec<_> = week.days.iter().flat_map(|d| &d.workouts).map(|w| (&*w.date, &*w.title)).collect();
    assert_eq!(titles, [("2027-01-04", "Day A"), ("2027-01-07", "Day B")]);

    for (start, weeks, expected) in [
        ("2027-01-03", 4, "startDate/outOfRange"),
        ("2028-02-01", 4, "startDate/outOfRange"),
        ("2027-01-04", 5, "weeks/invalid"),
    ] {
        assert_eq!(refusal(coach_save_plan(storage, &now, save(start, weeks)).await), expected);
    }
    let mut changed = save("2027-01-04", 4);
    changed.draft.days.pop();
    assert_eq!(refusal(coach_save_plan(storage, &now, changed).await), "draft/invalid");
    assert_eq!(routine_list(storage, &now).await.unwrap().len(), 2, "a refusal changes nothing");
}

#[tokio::test]
async fn a_new_plan_replaces_the_old_one_and_keeps_what_was_done() {
    let (_phone, core, view) = planned().await;
    let (storage, now) = (&core.account().unwrap().storage, monday());
    let first = view.plan.unwrap().days[0].routine.id;
    // The person moved Day A to another time, which makes a new schedule after the first day.
    let week = json!({ "fromDate": "2027-01-04", "toDate": "2027-01-10" });
    let workout = plan_get(storage, &now, req(week)).await.unwrap().days[0].workouts[0].clone();
    let request = json!({ "routineId": first, "occurrence": workout.occurrence, "utcOffsetMinutes": 420 });
    let session = gym_start(storage, &now, req(request)).await.unwrap().gym.unwrap();
    set(storage, &now, &session, 0, Some(60_000)).await;
    finish(storage, &later(&now, 40), session.session_id).await;
    let tuesday = at("2027-01-05T07:00", HOME);
    let id = workout.occurrence.schedule_id;
    let old = schedule_get(storage, &tuesday, req(json!({ "id": id }))).await.unwrap();
    let mut moved = serde_json::to_value(old).unwrap();
    moved["localTime"] = json!("06:00");
    schedule_save(storage, &tuesday, req(moved)).await.unwrap();

    let view = coach_save_plan(storage, &tuesday, save("2027-01-05", 8)).await.unwrap();
    assert_eq!((view.planned, view.done), (1, 1));
    assert_eq!(routine_list(storage, &tuesday).await.unwrap().len(), 2);
    let next = json!({ "fromDate": "2027-01-04", "toDate": "2027-01-17" });
    let days = plan_get(storage, &tuesday, req(next)).await.unwrap().days;
    let dates: Vec<_> = days.iter().flat_map(|d| &d.workouts).map(|w| (&*w.date, &*w.local_time)).collect();
    let evening = "18:00";
    assert_eq!(
        dates,
        [("2027-01-04", evening), ("2027-01-07", evening), ("2027-01-11", evening), ("2027-01-14", evening)]
    );
    let view = coach_end_plan(storage, &tuesday).await.unwrap();
    assert_eq!((view.plan, view.workouts.len()), (None, 1));
    let next = json!({ "fromDate": "2027-01-05", "toDate": "2027-01-17" });
    assert!(plan_get(storage, &tuesday, req(next)).await.unwrap().days.iter().all(|d| d.workouts.is_empty()));
}

#[tokio::test]
async fn a_workout_is_checked_and_its_targets_are_used_next_time() {
    let (phone, core, view) = planned().await;
    let (storage, now) = (&core.account().unwrap().storage, monday());
    let routine = view.plan.unwrap().days[0].routine.id;
    let workout = start(storage, &now, routine).await;
    let session = workout.session_id;
    set(storage, &now, &workout, 0, Some(60_000)).await;
    let own = json!({ "id": null, "name": "My secret move", "muscleGroup": "CORE" });
    let own = exercise_save(storage, &now, req(own)).await.unwrap().id;
    let add = json!({ "sessionId": session, "exerciseId": own });
    let workout = gym_exercise_add(storage, &now, req(add)).await.unwrap();
    set(storage, &now, &workout, 2, None).await;
    assert_eq!(refusal(core.coach_review_ask(&now, about(session)).await), "workout/open");
    finish(storage, &later(&now, 40), session).await;

    phone.server.reply("POST /ai/review", 200, review(200_000));
    let answer = core.coach_review_ask(&later(&now, 41), about(session)).await.unwrap();
    let sent = phone.server.seen("POST /ai/review").remove(0).body;
    assert_eq!(sent, serde_json::to_value(&answer.sent).unwrap(), "what is shown is what was sent");
    let done = |key: &str, group: &str, weight: Option<i64>| {
        json!({ "exercise": key, "muscleGroup": group, "targetSets": 3, "targetReps": 8, "restSeconds": 90,
            "sets": [{ "reps": 8, "weightG": weight }], "lastSets": [] })
    };
    let mut custom = done("custom-1", "CORE", None);
    let mut left_out = done("push-up", "CHEST", None);
    for field in ["targetSets", "targetReps", "restSeconds"] {
        custom[field] = Value::Null;
    }
    left_out["sets"] = json!([]);
    let expected = [done("back-squat", "LEGS", Some(60_000)), custom, left_out];
    assert_eq!(sent["exercises"], json!(expected));
    assert_eq!((&sent["minutes"], &sent["planned"], &sent["done"]), (&json!(40), &json!(0), &json!(1)));
    assert!(!sent.to_string().contains("secret") && !sent.to_string().contains("private"));

    // The answer is corrected on the phone too.
    let change = answer.review.unwrap().changes.remove(0);
    assert_eq!(change.weight_g, Some(63_000));
    assert!(answer.can_use && !answer.is_used);
    let request = CoachWorkoutRequest { session_id: session };
    let view = coach_review_use(storage, &now, request).await.unwrap();
    let day = &view.plan.unwrap().days[0];
    assert_eq!(day.weights[0].weight_g, 63_000);
    assert_eq!(
        (day.routine.exercises[0].target_sets, day.routine.exercises[0].rest_seconds),
        (Some(4), Some(120))
    );
    let again = CoachWorkoutRequest { session_id: session };
    assert!(matches!(coach_review_use(storage, &now, again).await, Err(CoreError::NotFound)));

    let next = at("2027-01-11T18:00", HOME);
    let workout = start(storage, &next, routine).await;
    let suggested = |w: &GymWorkout| (w.exercises[0].suggested_reps, w.exercises[0].suggested_weight_g);
    assert_eq!(suggested(&workout), (Some(8), Some(63_000)));
    let workout = set(storage, &next, &workout, 0, Some(65_000)).await;
    assert_eq!(suggested(&workout), (Some(8), Some(65_000)), "then the set before");
    finish(storage, &later(&next, 30), workout.session_id).await;
    let view = coach_get(storage, &next).await.unwrap();
    assert!(view.plan.unwrap().days[0].weights.is_empty(), "what was lifted counts now");
    // The first review is not about the newest workout any more.
    let old = coach_review_get(storage, &next, about(session)).await.unwrap();
    assert!(!old.can_use && old.is_used);
    let newest = coach_review_get(storage, &next, about(workout.session_id)).await.unwrap();
    assert_eq!(newest.sent.exercises[0].last_sets[0].weight_g, Some(60_000));
}

#[tokio::test]
async fn other_gym_workouts_get_a_review_without_targets() {
    let (phone, core) = Phone::signed_in().await;
    let (storage, now) = (&core.account().unwrap().storage, monday());
    agree(storage).await;
    let request = json!({ "routineId": null, "occurrence": null, "utcOffsetMinutes": 420 });
    let session = gym_start(storage, &now, req(request.clone())).await.unwrap().session_id;
    let exercises = exercise_list(storage, &now).await.unwrap();
    let squat = exercises.iter().find(|e| e.name == "back-squat").unwrap().id;
    let add = json!({ "sessionId": session, "exerciseId": squat });
    let workout = gym_exercise_add(storage, &now, req(add)).await.unwrap();
    set(storage, &now, &workout, 0, Some(60_000)).await;
    finish(storage, &later(&now, 10), session).await;
    phone.server.reply("POST /ai/review", 200, review(61_000));
    let answer = core.coach_review_ask(&now, about(session)).await.unwrap();
    assert!(answer.review.is_some() && !answer.can_use);
    let used = coach_review_use(storage, &now, CoachWorkoutRequest { session_id: session }).await;
    assert!(matches!(used, Err(CoreError::NotFound)));

    let empty = gym_start(storage, &later(&now, 20), req(request)).await.unwrap().session_id;
    finish(storage, &later(&now, 21), empty).await;
    assert_eq!(refusal(core.coach_review_ask(&now, about(empty)).await), "workout/empty");
    let view = coach_get(storage, &now).await.unwrap();
    let list: Vec<_> = view.workouts.iter().map(|w| (w.session_id, w.is_reviewed)).collect();
    assert_eq!(list, [(empty, false), (session, true)]);
    assert!(matches!(coach_review_get(storage, &now, about(Uuid::nil())).await, Err(CoreError::NotFound)));
}

#[tokio::test]
async fn an_archived_day_disappears_from_the_plan() {
    let (_phone, core, view) = planned().await;
    let (storage, now) = (&core.account().unwrap().storage, monday());
    let routine = view.plan.unwrap().days[0].routine.id;
    routine_archive(storage, &now, RoutineRequest { id: routine }).await.unwrap();
    let days = coach_get(storage, &now).await.unwrap().plan.unwrap().days;
    assert_eq!(days.iter().map(|d| d.weekday).collect::<Vec<_>>(), [4]);
    assert_eq!(coach_end_plan(storage, &now).await.unwrap().plan, None);
}

#[tokio::test]
async fn a_restored_phone_knows_the_coach_but_has_no_agreement() {
    let (_phone, core, _) = planned().await;
    let files = export(&core).await;
    assert!(!files.values().any(|bytes| bytes.windows(6).any(|part| part == b"Google")));
    let (_other, new) = Phone::signed_in().await;
    restore(&new, &files).await.unwrap();
    let (old, new_storage) = (&core.account().unwrap().storage, &new.account().unwrap().storage);
    let (old, new_view) =
        (coach_get(old, &monday()).await.unwrap(), coach_get(new_storage, &monday()).await.unwrap());
    assert_eq!(new_view, CoachView { agreement: None, ..old });

    // An invented number, and a day whose routine is not in the file.
    for (pointer, value) in [
        ("/coach/profile/heightCm", json!(20)),
        ("/coach/plan/days/0/routineId", json!(Uuid::from_u128(77))),
        ("/coach/plan/startDate", json!("soon")),
    ] {
        let mut bad = files.clone();
        let mut content = data(&files);
        *content.pointer_mut(pointer).unwrap() = value;
        bad.insert("fitness/data.json".into(), serde_json::to_vec(&content).unwrap());
        assert!(open(&new, &bad).await.is_err(), "{pointer}");
    }
    let mut older = files.clone();
    let mut content = data(&files);
    content.as_object_mut().unwrap().remove("coach");
    older.insert("fitness/data.json".into(), serde_json::to_vec(&content).unwrap());
    assert!(open(&new, &older).await.is_ok(), "a file of an older version");
}

#[tokio::test]
async fn a_damaged_review_does_not_stop_an_export() {
    let (_phone, core, view) = planned().await;
    let (storage, now) = (&core.account().unwrap().storage, monday());
    let workout = start(storage, &now, view.plan.unwrap().days[0].routine.id).await;
    set(storage, &now, &workout, 0, Some(60_000)).await;
    finish(storage, &later(&now, 5), workout.session_id).await;
    sql(&core, "UPDATE coach_workouts SET review = 'x', reviewed_at_ms = 5").await;
    let files = export(&core).await;
    assert_eq!(data(&files)["coach"]["workouts"][0]["review"], Value::Null);
}

#[tokio::test]
async fn administration_goes_through_without_a_trace() {
    let (phone, core) = Phone::signed_in().await;
    let usage = json!({ "requests": 0, "people": 0, "inputTokens": 0, "outputTokens": 0 });
    let settings = json!({ "hasSecret": true, "isOn": true, "provider": "GOOGLE", "address": "", "model": "m",
        "keyEnd": "7890", "isKeyReadable": true, "dailyLimit": 10, "today": usage, "month": usage });
    phone.server.reply("PUT /admin/ai", 200, settings);
    let request = json!({ "isOn": true, "provider": "GOOGLE", "address": "", "model": "m",
        "apiKey": "invented-key-7890", "dailyLimit": 10 });
    let answer = core.ai_settings_save(req(request.clone())).await.unwrap();
    assert_eq!(answer.key_end.as_deref(), Some("7890"));
    assert_eq!(phone.server.seen("PUT /admin/ai")[0].body, request);
    assert_eq!(phone.files_with("invented-key"), [] as [std::path::PathBuf; 0]);
    phone.server.reply("POST /admin/ai/test", 200, json!({ "ms": 900 }));
    assert_eq!(core.ai_test().await.unwrap().ms, 900);
}
