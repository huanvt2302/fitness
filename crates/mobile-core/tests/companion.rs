#![allow(clippy::unwrap_used, clippy::expect_used)]
mod common;

use common::{HOME, Phone, at, refusal, req};
use fitness_contracts::*;
use fitness_mobile_core::{
    Now, Storage,
    activities::activity_create,
    companion::{companion_get, companion_seen},
    personal::personal_save,
};
use serde_json::json;

async fn train(storage: &Storage, now: &Now) {
    let entry = json!({ "activityType": "WALKING", "title": null, "startedAtMs": now.wall_ms - 1_800_000,
        "endedAtMs": now.wall_ms, "utcOffsetMinutes": 420, "activeMs": 1_800_000, "distanceM": null,
        "notes": null, "occurrence": null });
    activity_create(storage, now, req(entry)).await.unwrap();
}

async fn weigh(storage: &Storage, now: &Now, weight_g: Option<i64>) {
    let profile = PersonalProfile { height_cm: Some(170), weight_g, ..PersonalProfile::default() };
    let request = PersonalSaveRequest { profile, step: PersonalStep::Body, is_finished: false };
    personal_save(storage, now, request).await.unwrap();
}

fn animal(view: &Companion) -> (Species, u8) {
    (view.form.species, view.form.stage)
}

#[tokio::test]
async fn weeks_with_two_days_raise_the_level_and_the_animal_grows() {
    let (_phone, core) = Phone::signed_in().await;
    let storage = &core.account().unwrap().storage;
    let now = at("2027-02-03T19:00", HOME);
    let view = companion_get(storage, &now).await.unwrap();
    assert_eq!((view.level, view.days, view.days_needed, view.is_new), (1, 0, 2, false));
    assert_eq!(animal(&view), (Species::Fox, 1));

    for day in ["2027-01-04", "2027-01-05", "2027-01-11", "2027-01-17", "2027-01-20", "2027-02-01"] {
        train(storage, &at(&format!("{day}T18:00"), HOME)).await;
    }
    let view = companion_get(storage, &now).await.unwrap();
    assert_eq!((view.level, view.days), (3, 1), "one day in a week takes nothing away");
    train(storage, &now).await;
    let view = companion_get(storage, &now).await.unwrap();
    assert_eq!((view.level, view.days, animal(&view), view.is_new), (4, 2, (Species::Fox, 2), true));

    // Two good weeks came before, but nothing was done in the week of 25 January.
    assert_eq!((view.streak, view.color, view.colors.as_slice()), (1, 1, [1, 2, 4, 8, 12].as_slice()));

    let seen = companion_seen(storage, &now, req(json!({ "species": "FOX", "stage": 2 }))).await.unwrap();
    assert!(!seen.is_new);
    let wrong = companion_seen(storage, &now, req(json!({ "species": "FOX", "stage": 4 }))).await;
    assert_eq!(refusal(wrong), "choice/invalid");
}

#[tokio::test]
async fn the_first_animal_follows_the_bmi_only_toward_normal() {
    let (_phone, core) = Phone::signed_in().await;
    let storage = &core.account().unwrap().storage;
    let now = at("2027-02-03T19:00", HOME);
    for (weight_g, species) in [
        (Some(80_000), Species::Bear),
        (Some(70_000), Species::Raccoon),
        (Some(80_000), Species::Raccoon),
        (Some(60_000), Species::Fox),
        (Some(50_000), Species::Fox),
        // Clearing the weight forgets the range.
        (None, Species::Fox),
        (Some(50_000), Species::Squirrel),
    ] {
        weigh(storage, &now, weight_g).await;
        let view = companion_get(storage, &now).await.unwrap();
        assert_eq!((animal(&view), view.level), ((species, 1), 1), "{weight_g:?}");
    }
    core.data_delete_local().await.unwrap();
    let rows: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM companion").fetch_one(storage.reader()).await.unwrap();
    assert_eq!(rows, 0);
}
