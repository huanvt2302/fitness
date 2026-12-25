#![allow(clippy::unwrap_used, clippy::expect_used)]
mod common;

use common::{
    NOW, at,
    health::{Fake, HOUR, counted, import, list, run},
    refusal, req, storage,
};
use fitness_contracts::{ActivityDto, ActivityOrigin, OverlapChoice, OverlapRequest};
use fitness_domain::{ActivityType, DataSource, NewActivity};
use fitness_mobile_core::{
    CoreError, Storage,
    activities::{activity_create, activity_delete},
    overlap::{choose, origin},
};
use serde_json::json;
use tempfile::TempDir;
use uuid::Uuid;

/// The person's own recording of the invented run, moved by some minutes.
async fn own(store: &Storage, hours_ago: i64, minutes: i64) -> ActivityDto {
    let started_at_ms = NOW - hours_ago * HOUR + minutes * 60_000;
    let data = NewActivity {
        activity_type: ActivityType::Running,
        source: DataSource::Gps,
        title: None,
        started_at_ms,
        ended_at_ms: started_at_ms + 1_800_000,
        utc_offset_minutes: 420,
        active_ms: 1_800_000,
        distance_m: None,
        avg_heart_rate_bpm: None,
        notes: None,
    };
    store.create_activity(data, NOW).await.unwrap()
}

async fn decide(
    store: &Storage,
    a: Uuid,
    b: Uuid,
    choice: OverlapChoice,
) -> Result<ActivityOrigin, CoreError> {
    choose(store, OverlapRequest { activity_id: a, other_id: b, choice }).await
}

async fn by_app(store: &Storage, app: &str) -> ActivityDto {
    list(store).await.into_iter().find(|a| a.source_app.as_deref() == Some(app)).unwrap()
}

/// The invented run as another app recorded it, one minute later for each step.
fn from(app: &str, minutes: i64, rate: Option<u16>) -> fitness_domain::health::ExternalExercise {
    let mut record = run(app, 5);
    record.source_name = Some(app.into());
    record.start_ms += minutes * 60_000;
    record.end_ms += minutes * 60_000;
    record.avg_heart_rate_bpm = rate;
    record
}

#[tokio::test]
async fn the_same_run_from_two_sources_counts_once() {
    let dir = TempDir::new().unwrap();
    let (store, fake) = (storage(&dir).await, Fake::default());
    fake.put(run("phone", 5));
    let mut watch = run("watch", 5);
    watch.start_ms += 60_000;
    watch.avg_heart_rate_bpm = Some(150);
    fake.put(watch);
    import(&store, &fake).await.unwrap();
    let items = list(&store).await;
    assert_eq!((items.len(), counted(&items)), (2, 1));
    let winner = items.iter().find(|a| a.superseded_by.is_none()).unwrap();
    assert_eq!(winner.avg_heart_rate_bpm, Some(150));
    // Deleting the winner brings the other one back into the totals.
    fake.delete("watch");
    import(&store, &fake).await.unwrap();
    let items = list(&store).await;
    assert_eq!((items.len(), counted(&items)), (1, 1));
}

#[tokio::test]
async fn an_own_recording_is_preferred_and_its_deletion_places_the_others_again() {
    let dir = TempDir::new().unwrap();
    let (store, fake) = (storage(&dir).await, Fake::default());
    let mine = own(&store, 5, 0).await;
    for (app, rate) in [("I", None), ("J", Some(150))] {
        fake.put(from(app, 1, rate));
    }
    import(&store, &fake).await.unwrap();
    for app in ["I", "J"] {
        assert_eq!(by_app(&store, app).await.superseded_by, Some(mine.id));
    }
    let shown = origin(&store, mine.id).await.unwrap();
    assert_eq!(shown.imported, None);
    assert_eq!(shown.same.iter().map(|s| (s.merged, s.counted)).collect::<Vec<_>>(), [(true, false); 2]);

    let now = at("2027-01-15T15:00", "Asia/Ho_Chi_Minh");
    activity_delete(&store, &now, req(json!({ "id": mine.id }))).await.unwrap();
    // The one with more values counts, and the other one links to it.
    let winner = by_app(&store, "J").await;
    assert_eq!(winner.superseded_by, None);
    assert_eq!(by_app(&store, "I").await.superseded_by, Some(winner.id));
}

#[tokio::test]
async fn an_own_entry_takes_over_what_was_imported_before() {
    let dir = TempDir::new().unwrap();
    let (store, fake) = (storage(&dir).await, Fake::default());
    fake.put(from("I", 0, None));
    import(&store, &fake).await.unwrap();
    let now = at("2027-01-15T15:00", "Asia/Ho_Chi_Minh");
    let start = by_app(&store, "I").await.started_at_ms;
    let entry = json!({ "activityType": "RUNNING", "title": null, "startedAtMs": start, "endedAtMs": start + 1_800_000,
        "utcOffsetMinutes": 420, "activeMs": 1_800_000, "distanceM": null, "notes": null, "occurrence": null });
    let mine = activity_create(&store, &now, req(entry)).await.unwrap();
    assert_eq!(mine.superseded_by, None);
    assert_eq!(by_app(&store, "I").await.superseded_by, Some(mine.id));
}

#[tokio::test]
async fn a_choice_of_the_person_survives_later_imports() {
    let dir = TempDir::new().unwrap();
    let (store, fake) = (storage(&dir).await, Fake::default());
    let mine = own(&store, 5, 0).await;
    fake.put(from("I", 1, None));
    fake.put(from("J", 2, None));
    import(&store, &fake).await.unwrap();
    let i = by_app(&store, "I").await;
    let after = decide(&store, mine.id, i.id, OverlapChoice::Separate).await.unwrap();
    assert_eq!(
        after.same.iter().map(|s| (s.activity.id == i.id, s.merged, s.counted)).collect::<Vec<_>>(),
        [(true, false, true), (false, true, false)]
    );
    // Both changes come from the source, and J is still not counted a second time.
    for (app, minutes) in [("I", 1), ("J", 2)] {
        let mut record = from(app, minutes, Some(140));
        record.modified_ms = 2;
        fake.put(record);
    }
    assert_eq!(import(&store, &fake).await.unwrap().updated, 2);
    let items = list(&store).await;
    assert_eq!((items.len(), counted(&items)), (3, 2));
    assert!(by_app(&store, "J").await.superseded_by.is_some());
    assert_eq!(by_app(&store, "I").await.superseded_by, None);

    // Together again: the own one counts, and nothing is linked to a hidden one.
    decide(&store, i.id, mine.id, OverlapChoice::Merge).await.unwrap();
    let items = list(&store).await;
    assert_eq!(counted(&items), 1);
    let links: Vec<_> = items.iter().filter_map(|a| a.superseded_by).collect();
    assert_eq!(links, [mine.id, mine.id]);
    assert_eq!(refusal(decide(&store, i.id, mine.id, OverlapChoice::Merge).await), "otherId/notSame");
}

#[tokio::test]
async fn an_own_session_is_never_hidden_by_a_reviewed_import() {
    let dir = TempDir::new().unwrap();
    let (store, fake) = (storage(&dir).await, Fake::default());
    fake.put(from("I", 0, None));
    fake.put(from("J", 1, None));
    import(&store, &fake).await.unwrap();
    let (i, j) = (by_app(&store, "I").await, by_app(&store, "J").await);
    decide(&store, i.id, j.id, OverlapChoice::Separate).await.unwrap();
    let now = at("2027-01-15T15:00", "Asia/Ho_Chi_Minh");
    let entry = json!({ "activityType": "RUNNING", "title": null, "startedAtMs": i.started_at_ms,
        "endedAtMs": i.ended_at_ms, "utcOffsetMinutes": 420, "activeMs": 1_800_000, "distanceM": null,
        "notes": null, "occurrence": null });
    let mine = activity_create(&store, &now, req(entry)).await.unwrap();
    assert_eq!(mine.superseded_by, None);
    assert_eq!(counted(&list(&store).await), 3);
}

#[tokio::test]
async fn different_or_own_workouts_cannot_be_merged() {
    let dir = TempDir::new().unwrap();
    let (store, fake) = (storage(&dir).await, Fake::default());
    fake.put(from("I", 0, None));
    let mine = own(&store, 5, 20).await;
    let second = own(&store, 5, 21).await;
    import(&store, &fake).await.unwrap();
    let i = by_app(&store, "I").await;
    // Only 10 of 30 minutes are shared.
    assert_eq!(i.superseded_by, None);
    for (a, b) in [(mine.id, i.id), (mine.id, second.id), (mine.id, mine.id)] {
        assert_eq!(refusal(decide(&store, a, b, OverlapChoice::Merge).await), "otherId/notSame");
        assert_eq!(refusal(decide(&store, a, b, OverlapChoice::Separate).await), "otherId/notSame");
    }
    assert_eq!(refusal(origin(&store, Uuid::from_u128(9)).await), "not found");
}
