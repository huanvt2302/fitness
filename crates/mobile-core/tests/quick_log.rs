//! Quick logs (F32): a workout that is written down afterwards.
#![allow(clippy::unwrap_used, clippy::expect_used)]
mod common;

use common::{
    JPEG, NOW, Phone, at,
    health::{Fake, HOUR, counted, import, list, run},
    refusal, req,
    transfer::{data, export, open, restore},
};
use fitness_contracts::{ActivityDetail, EditScope, MuscleGroup, SessionType, SourceKind};
use fitness_domain::ActivityType;
use fitness_mobile_core::{
    CoreError, MobileCore, Now,
    activities::{activity_delete, activity_get, activity_update},
    plans, workouts,
};
use serde_json::{Value, json};
use uuid::Uuid;

/// The moment of the records in `common::health`.
fn now() -> Now {
    Now { wall_ms: NOW, ..at("2027-01-15T15:00", common::HOME) }
}

/// Began this long ago and took an hour.
fn log(hours_ago: i64) -> Value {
    let start = NOW - hours_ago * HOUR;
    json!({ "id": null, "startedAtMs": start, "endedAtMs": start + HOUR, "utcOffsetMinutes": 420, "muscles": [],
        "notes": null, "photoDraftId": null, "removePhoto": false, "occurrence": null })
}

fn with(mut request: Value, changes: Value) -> Value {
    let changes = changes.as_object().unwrap().clone();
    request.as_object_mut().unwrap().extend(changes);
    request
}

async fn save(core: &MobileCore, request: Value) -> Result<ActivityDetail, CoreError> {
    core.quick_log_save(&now(), req(request)).await
}

#[tokio::test]
async fn date_start_and_end_are_enough() {
    let (_phone, core) = Phone::signed_in().await;
    let detail = save(&core, log(20)).await.unwrap();
    let activity = &detail.activity;
    assert_eq!((activity.source, activity.session_type), (SourceKind::Manual, Some(SessionType::QuickLog)));
    assert_eq!((activity.active_ms, activity.distance_m, activity.avg_heart_rate_bpm), (HOUR, None, None));
    assert_eq!((&activity.title, &activity.notes, detail.edit), (&None, &None, EditScope::QuickLog));
    let quick = detail.quick_log.unwrap();
    assert!(quick.muscles.is_empty() && quick.photo.is_none() && detail.gym.is_none());

    let start = NOW - 20 * HOUR;
    for (end, reason) in
        [(0, "tooShort"), (-HOUR, "tooShort"), (13 * HOUR, "overHalfDay"), (30_000, "tooShort")]
    {
        let wrong = with(log(20), json!({ "endedAtMs": start + end }));
        assert_eq!(refusal(save(&core, wrong).await), format!("endedAt/{reason}"));
    }
    let future = with(log(1), json!({ "endedAtMs": NOW + HOUR }));
    assert_eq!(refusal(save(&core, future).await), "endedAt/inFuture");
}

#[tokio::test]
async fn everything_can_be_changed_and_the_photo_leaves_with_the_workout() {
    let (phone, core) = Phone::signed_in().await;
    let storage = core.account().unwrap().storage.clone();
    let draft = phone.draft(&core).await.draft_id;
    let more = json!({ "muscles": ["LEGS", "CHEST", "LEGS"], "notes": "Đau vai nhẹ", "photoDraftId": draft });
    let saved = save(&core, with(log(20), more)).await.unwrap();
    let id = saved.activity.id;
    let quick = saved.quick_log.unwrap();
    assert_eq!(quick.muscles, [MuscleGroup::Chest, MuscleGroup::Legs]);
    let photo = quick.photo.unwrap();
    assert_eq!((photo.width, photo.height), (40, 30));
    let address = format!("/workout/{}", photo.id);
    assert_eq!(core.picture(&address).await.unwrap(), JPEG);
    assert!(core.picture(&format!("/draft/{draft}")).await.is_err(), "the draft was used");
    assert_eq!(
        phone.server.seen("PUT").len() + phone.server.seen("POST /media").len(),
        0,
        "nothing is uploaded"
    );

    // The photo stays until it is exchanged or removed.
    let change = json!({ "id": id, "muscles": ["BACK"], "notes": null, "endedAtMs": NOW - 18 * HOUR });
    let changed = save(&core, with(log(20), change.clone())).await.unwrap();
    assert_eq!((changed.activity.active_ms, changed.activity.notes), (2 * HOUR, None));
    let quick = changed.quick_log.unwrap();
    assert_eq!((quick.muscles, quick.photo.unwrap().id), (vec![MuscleGroup::Back], photo.id));
    let draft = phone.draft(&core).await.draft_id;
    let new = with(log(20), json!({ "id": id, "photoDraftId": draft }));
    let new = save(&core, new).await.unwrap().quick_log.unwrap().photo.unwrap().id;
    assert_ne!(new, photo.id);
    assert_eq!(refusal(core.picture(&address).await), "not found");
    let gone = save(&core, with(log(20), json!({ "id": id, "removePhoto": true }))).await.unwrap();
    assert_eq!(gone.quick_log.unwrap().photo, None);

    // The usual form cannot change it, and this one cannot change others.
    let usual = json!({ "id": id, "activityType": "GYM", "title": null, "startedAtMs": NOW - 20 * HOUR,
        "utcOffsetMinutes": 420, "activeMs": HOUR, "distanceM": null, "notes": null });
    assert_eq!(refusal(activity_update(&storage, &now(), req(usual)).await), "source/locked");
    assert_eq!(refusal(save(&core, with(log(20), json!({ "id": Uuid::from_u128(9) }))).await), "not found");
    let missing = with(log(20), json!({ "photoDraftId": Uuid::from_u128(9) }));
    assert_eq!(refusal(save(&core, missing).await), "not found");

    let draft = phone.draft(&core).await.draft_id;
    save(&core, with(log(20), json!({ "id": id, "photoDraftId": draft, "muscles": ["CORE"] })))
        .await
        .unwrap();
    activity_delete(&storage, &now(), req(json!({ "id": id }))).await.unwrap();
    for table in ["SELECT COUNT(*) FROM workout_photos", "SELECT COUNT(*) FROM session_muscles"] {
        let left: i64 = sqlx::query_scalar(table).fetch_one(storage.reader()).await.unwrap();
        assert_eq!(left, 0, "{table}");
    }
    assert_eq!(phone.files_with("JFIF"), [] as [std::path::PathBuf; 0]);
}

#[tokio::test]
async fn an_import_of_the_same_workout_counts_once_in_either_order() {
    let (_phone, core) = Phone::signed_in().await;
    let storage = core.account().unwrap().storage.clone();
    let fake = Fake::default();
    let watch = |name: &str, hours: i64| {
        let mut record = run(name, hours);
        record.activity_type = ActivityType::Gym;
        record.distance_m = None;
        record
    };
    // The import is there first.
    fake.put(watch("early", 5));
    import(&storage, &fake).await.unwrap();
    let first = with(log(5), json!({ "endedAtMs": NOW - 5 * HOUR + 1_900_000 }));
    let first = save(&core, first).await.unwrap().activity;
    // The import comes later.
    let second = with(log(30), json!({ "endedAtMs": NOW - 30 * HOUR + 1_900_000 }));
    let second = save(&core, second).await.unwrap().activity;
    fake.put(watch("late", 30));
    import(&storage, &fake).await.unwrap();
    let all = list(&storage).await;
    assert_eq!((all.len(), counted(&all)), (4, 2));
    let hidden = all.iter().filter_map(|activity| activity.superseded_by).collect::<Vec<_>>();
    assert!(hidden.contains(&first.id) && hidden.contains(&second.id), "the own record is counted: {all:?}");
    // Moved to another day, both are workouts of their own.
    save(&core, with(log(60), json!({ "id": first.id }))).await.unwrap();
    assert_eq!(counted(&list(&storage).await), 3);
}

#[tokio::test]
async fn a_planned_workout_is_done_by_its_record() {
    let (_phone, core) = Phone::signed_in().await;
    let storage = core.account().unwrap().storage.clone();
    let plan = json!({ "id": null, "title": "Ngày chân", "activityType": "GYM", "routineId": null,
        "isRestDay": false, "startDate": "2027-01-15", "endDate": null, "localTime": "06:00", "weekdays": [],
        "plannedMinutes": null, "reminderMinutesBefore": null });
    let schedule = plans::schedule_save(&storage, &now(), req(plan)).await.unwrap();
    let at = json!({ "scheduleId": schedule.id, "originalDate": "2027-01-15" });
    let detail = save(&core, with(log(5), json!({ "occurrence": at }))).await.unwrap();
    assert_eq!(detail.activity.title.as_deref(), Some("Ngày chân"));
    let view = req(json!({ "fromDate": "2027-01-15", "toDate": "2027-01-15" }));
    let plan = plans::plan_get(&storage, &now(), view).await.unwrap();
    assert_eq!(plan.days[0].workouts[0].session_id, Some(detail.activity.id));
}

#[tokio::test]
async fn both_kinds_are_saved_and_restored_and_an_older_app_is_told() {
    let (phone, core) = Phone::signed_in().await;
    let storage = core.account().unwrap().storage.clone();
    let draft = phone.draft(&core).await.draft_id;
    let quick = json!({ "muscles": ["CHEST", "ARMS"], "photoDraftId": draft });
    let quick = save(&core, with(log(20), quick)).await.unwrap();
    let old = export(&core).await;
    let exercise = fitness_mobile_core::gym::exercise_list(&storage, &now()).await.unwrap()[0].id;
    let start = json!({ "routineId": null, "occurrence": null, "utcOffsetMinutes": 420, "sessionType": "GUIDED_WORKOUT",
        "exercises": [{ "exerciseId": exercise, "targetSets": 1, "targetReps": 5, "restSeconds": null }] });
    let guided = workouts::gym_start(&storage, &now(), req(start)).await.unwrap().gym.unwrap();
    let tap =
        json!({ "sessionId": guided.session_id, "workoutExerciseId": guided.exercises[0].id, "number": 1 });
    fitness_mobile_core::gym::guided_set_done(&storage, &now(), req(tap)).await.unwrap();
    let finish = json!({ "sessionId": guided.session_id, "title": null, "notes": null, "activeMs": null, "distanceM": null });
    let finished = common::later(&now(), 20);
    workouts::session_finish(&storage, &finished, req(finish)).await.unwrap();

    let files = export(&core).await;
    let manifest: Value = serde_json::from_slice(&files["manifest.json"]).unwrap();
    assert_eq!(manifest["formatVersion"], 2);
    let photo = quick.quick_log.as_ref().unwrap().photo.as_ref().unwrap().id;
    let name = format!("fitness/photos/{photo}.jpg");
    assert_eq!(files[&name], JPEG);
    let sets = String::from_utf8(files["fitness/sets.csv"].clone()).unwrap();
    assert!(sets.contains(",1,,\r\n"), "an unknown number is an empty cell: {sets}");

    core.data_delete_local().await.unwrap();
    assert!(phone.files_with("JFIF").is_empty());
    assert_eq!(restore(&core, &files).await.unwrap().activities, 2);
    assert_eq!(data(&export(&core).await), data(&files));
    let again = activity_get(&storage, &now(), req(json!({ "id": quick.activity.id }))).await.unwrap();
    assert_eq!(again, quick);
    assert_eq!(core.picture(&format!("/workout/{photo}")).await.unwrap(), JPEG);

    // A photo that is missing, is no picture, or belongs to nothing.
    let mut missing = old.clone();
    missing.remove(&name);
    let mut other = old.clone();
    other.insert(name.clone(), b"<script>".to_vec());
    let mut extra = old.clone();
    extra.insert(format!("fitness/photos/{}.jpg", Uuid::from_u128(9)), JPEG.to_vec());
    for files in [missing, other, extra] {
        assert_eq!(refusal(open(&core, &files).await), "file/damaged");
    }
}

/// Without anything new, an app of 0.13 can still read the file.
#[tokio::test]
async fn earlier_records_keep_the_earlier_format() {
    let (_phone, core) = Phone::signed_in().await;
    common::transfer::sql(&core, common::transfer::RECORDS).await;
    let files = export(&core).await;
    let manifest: Value = serde_json::from_slice(&files["manifest.json"]).unwrap();
    assert_eq!(manifest["formatVersion"], 1);
    let text = data(&files)["activities"].to_string();
    for new in ["sessionType", "muscles", "photo"] {
        assert!(!text.contains(&format!("\"{new}\"")), "{new}");
    }
}
