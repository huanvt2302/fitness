#![allow(clippy::unwrap_used, clippy::expect_used)]
mod common;

use common::{
    HOME, Phone, at,
    fake::Fault,
    refusal, req,
    transfer::{data, export, open, restore},
};
use fitness_contracts::*;
use fitness_mobile_core::{
    Now, Storage,
    coach::{coach_agree, coach_get, coach_save_plan},
    gym::exercise_list,
    personal::{personal_get, personal_save, program_list},
    plans::{plan_get, schedule_get},
};
use serde_json::{Value, json};

fn monday() -> Now {
    at("2027-01-04T07:00", HOME)
}

fn profile() -> Value {
    json!({ "sex": "FEMALE", "age": 36, "heightCm": 171, "weightG": 78_000, "level": "INTERMEDIATE", "goals": ["LOSE_WEIGHT"],
        "muscles": ["ARMS", "CORE"], "activities": ["RUNNING", "GYM"], "equipment": "DUMBBELLS", "minutes": 30,
        "weekdays": [2, 6], "workoutTime": "06:30", "reminderMinutes": 60 })
}

async fn save(storage: &Storage, now: &Now, profile: &Value, step: &str) -> PersonalView {
    let request = json!({ "profile": profile, "step": step, "isFinished": step == "RESULT" });
    personal_save(storage, now, req(request)).await.unwrap()
}

#[tokio::test]
async fn progress_and_values_are_kept() {
    let (_phone, core) = Phone::signed_in().await;
    let storage = &core.account().unwrap().storage;
    let view = personal_get(storage, &monday()).await.unwrap();
    assert_eq!((view.step, view.is_finished, &view.bmi), (None, false, &None));
    assert_eq!(view.profile, PersonalProfile::default());
    assert_eq!(view.missing.len(), 5);

    let view = save(storage, &monday(), &profile(), "MUSCLES").await;
    assert_eq!((view.step, view.is_finished), (Some(PersonalStep::Muscles), false));
    assert_eq!(view.profile, req(profile()));
    assert_eq!(view.bmi, Some(Bmi { tenths: 267, class: BmiClass::High }));
    assert_eq!(
        (view.missing.as_slice(), personal_get(storage, &monday()).await.unwrap()),
        (&[][..], view.clone())
    );
    let next_year = personal_get(storage, &at("2028-03-01T07:00", HOME)).await.unwrap();
    assert_eq!(next_year.profile.age, Some(37));

    let mut without = profile();
    for field in ["age", "heightCm", "weightG", "workoutTime", "reminderMinutes"] {
        without[field] = Value::Null;
    }
    let view = save(storage, &monday(), &without, "RESULT").await;
    assert_eq!((view.bmi, view.missing), (None, vec![PersonalStep::Body]), "a value can be removed again");
}

#[tokio::test]
async fn impossible_values_are_refused() {
    let (_phone, core) = Phone::signed_in().await;
    let storage = &core.account().unwrap().storage;
    for (field, value, expected) in [
        ("age", json!(17), "age/outOfRange"),
        ("heightCm", json!(20), "heightCm/outOfRange"),
        ("weightG", json!(1), "bodyWeightG/outOfRange"),
        ("minutes", json!(5), "minutes/outOfRange"),
        ("weekdays", json!([1, 2, 3, 4, 5, 6, 7]), "weekdays/coachDays"),
        ("workoutTime", json!("25:00"), "localTime/invalid"),
        ("reminderMinutes", json!(2000), "reminderMinutes/outOfRange"),
        ("goals", json!(["MUSCLE", "MUSCLE"]), "choice/invalid"),
        ("muscles", json!(["FULL_BODY"]), "muscles/invalid"),
    ] {
        let mut wrong = profile();
        wrong[field] = value;
        let request = json!({ "profile": wrong, "step": "BODY", "isFinished": false });
        assert_eq!(refusal(personal_save(storage, &monday(), req(request)).await), expected);
    }
    assert_eq!(personal_get(storage, &monday()).await.unwrap().step, None, "a refusal changes nothing");
}

/// The interface gives the days their names.
fn draft(program: &Program) -> Value {
    let days: Vec<Value> = program
        .days
        .iter()
        .map(|d| json!({ "weekday": d.weekday, "name": "Day", "focus": "", "exercises": d.exercises }))
        .collect();
    json!({ "summary": "", "progression": "", "days": days })
}

#[tokio::test]
async fn a_ready_made_plan_goes_into_the_calendar_without_ai() {
    let (phone, core) = Phone::signed_in().await;
    let (storage, now) = (&core.account().unwrap().storage, monday());
    // Also for a person who left out everything.
    let programs = program_list(storage, &now).await.unwrap();
    assert_eq!((programs.len(), programs[0].key), (5, ProgramKey::Start));
    for program in &programs {
        let request =
            json!({ "draft": draft(program), "startDate": "2027-01-04", "localTime": "18:00", "weeks": 4 });
        let view = coach_save_plan(storage, &now, req(request)).await.unwrap();
        let days = view.plan.unwrap().days;
        assert_eq!(days.iter().map(|d| d.weekday).collect::<Vec<_>>(), [1, 3, 5]);
        let kept: Vec<usize> = days.iter().map(|d| d.routine.exercises.len()).collect();
        assert_eq!(
            kept,
            program.days.iter().map(|d| d.exercises.len()).collect::<Vec<_>>(),
            "nothing is lost"
        );
    }

    save(storage, &now, &profile(), "RESULT").await;
    let programs = program_list(storage, &now).await.unwrap();
    assert_eq!((programs[0].key, programs[0].is_suggested), (ProgramKey::Circuit, true));
    let known = exercise_list(storage, &now).await.unwrap();
    let targets = programs.iter().flat_map(|p| &p.days).flat_map(|d| &d.exercises);
    assert!(targets.clone().count() > 0);
    assert!(targets.clone().all(|t| known.iter().any(|e| e.name == t.exercise)));
    let request =
        json!({ "draft": draft(&programs[0]), "startDate": "2027-01-04", "localTime": "06:30", "weeks": 4 });
    coach_save_plan(storage, &now, req(request)).await.unwrap();
    let week = json!({ "fromDate": "2027-01-04", "toDate": "2027-01-10" });
    let week = plan_get(storage, &now, req(week)).await.unwrap();
    let workouts: Vec<_> = week.days.iter().flat_map(|d| &d.workouts).collect();
    assert_eq!(workouts.iter().map(|w| w.date.as_str()).collect::<Vec<_>>(), ["2027-01-05", "2027-01-09"]);
    let id = workouts[0].occurrence.schedule_id;
    let schedule = schedule_get(storage, &now, req(json!({ "id": id }))).await.unwrap();
    assert_eq!((schedule.planned_minutes, schedule.reminder_minutes_before), (Some(30), Some(60)));
    assert!(phone.server.seen("POST /ai").is_empty());
}

#[tokio::test]
async fn only_the_shown_values_reach_the_ai() {
    let (phone, core) = Phone::signed_in().await;
    let (storage, now) = (&core.account().unwrap().storage, monday());
    coach_agree(storage, &now, req(json!({ "service": "Google", "afterEachWorkout": false }))).await.unwrap();
    save(storage, &now, &profile(), "RESULT").await;
    phone.server.fault("POST /ai/plan", Fault::Problem(409, "CONFLICT", "ai", "busy"));
    core.coach_ask_plan(&now, req(json!({ "language": "VI" }))).await.unwrap_err();
    let sent = json!({ "heightCm": 171, "weightG": 78_000, "goal": "LOSE_WEIGHT", "level": "INTERMEDIATE",
        "equipment": "DUMBBELLS", "minutes": 30, "weekdays": [2, 6], "muscles": ["ARMS", "CORE"] });
    assert_eq!(phone.server.seen("POST /ai/plan")[0].body["profile"], sent);
}

#[tokio::test]
async fn the_values_are_in_the_file_and_an_older_file_can_be_read() {
    let (_phone, core) = Phone::signed_in().await;
    let storage = &core.account().unwrap().storage;
    let told = save(storage, &monday(), &profile(), "HEALTH").await;
    let files = export(&core).await;
    assert_eq!(data(&files)["personal"]["birthYear"], 1991);

    let (_other, new) = Phone::signed_in().await;
    let new_storage = &new.account().unwrap().storage;
    // The first start opens the steps, which must not keep the values of the file away.
    let empty = json!(PersonalProfile::default());
    save(new_storage, &monday(), &empty, "GOALS").await;
    restore(&new, &files).await.unwrap();
    assert_eq!(personal_get(new_storage, &monday()).await.unwrap(), told);
    let mut own = profile();
    own["heightCm"] = json!(180);
    save(new_storage, &monday(), &own, "RESULT").await;
    restore(&new, &files).await.unwrap();
    let kept = personal_get(new_storage, &monday()).await.unwrap();
    assert_eq!(kept.profile.height_cm, Some(180), "what the phone has stays");

    // 0.8 saved the values with the coach.
    let mut content = data(&files);
    content.as_object_mut().unwrap().remove("personal");
    content["coach"] = json!({ "plan": null, "workouts": [], "profile": { "heightCm": 160, "weightG": 50_000,
        "goal": "STRENGTH", "level": "ADVANCED", "equipment": "GYM", "minutes": 60, "weekdays": [7] } });
    let mut old = files.clone();
    old.insert("fitness/data.json".into(), serde_json::to_vec(&content).unwrap());
    let (_third, third) = Phone::signed_in().await;
    assert!(open(&third, &old).await.is_ok());
    restore(&third, &old).await.unwrap();
    let view = coach_get(&third.account().unwrap().storage, &monday()).await.unwrap().profile.unwrap();
    assert_eq!((view.height_cm, view.goal, view.weekdays), (160, CoachGoal::Strength, vec![7]));
}

/// A phone that used the coach of 0.8.
#[tokio::test]
async fn the_values_of_the_coach_move_to_the_new_table() {
    let pool =
        sqlx::sqlite::SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await.unwrap();
    let mut old = sqlx::migrate::Migrator::new(std::path::Path::new("migrations")).await.unwrap();
    let all = old.migrations.to_vec();
    old.migrations = all.iter().filter(|step| step.version < 10).cloned().collect::<Vec<_>>().into();
    old.run(&pool).await.unwrap();
    let row = "INSERT INTO coach_profile VALUES (1,171,65500,'MUSCLE','BEGINNER','GYM',45,9,5)";
    sqlx::raw_sql(row).execute(&pool).await.unwrap();
    old.migrations = all.into();
    old.run(&pool).await.unwrap();
    let moved: (i64, i64, String, u8, Option<String>, bool) = sqlx::query_as(
        "SELECT height_cm, weight_g, goals, weekday_mask, step, is_finished FROM personal_profile",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(moved, (171, 65_500, "[\"MUSCLE\"]".into(), 9, None, false));
}
