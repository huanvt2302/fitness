//! Groups, challenges, events and notifications on the phone. Who may see what is the server's work.
#![allow(clippy::unwrap_used, clippy::expect_used)]
mod common;

use common::{Phone, eventually, fake::Fault, later, refusal, req, user};
use fitness_contracts::{ErrorCode, IpcError, PostVisibility, UploadState};
use fitness_mobile_core::{CoreError, MobileCore, Now};
use jiff::tz::TimeZone;
use serde_json::{Value, json};

const DAY: u64 = 24 * 60 * 60;

fn person(n: u128, name: &str) -> Value {
    json!({ "id": user(n), "username": name, "displayName": name, "avatarVersion": null })
}

fn member(n: u128, name: &str) -> Value {
    json!({ "user": person(n, name), "relationship": { "kind": "FRIEND", "isCloseFriend": false } })
}

fn now(phone: &Phone) -> Now {
    Now::read(&*phone.clock, 1, TimeZone::UTC)
}

fn day(phone: &Phone, offset: i64) -> String {
    let now = now(phone);
    let at = jiff::Timestamp::from_millisecond(now.wall_ms + offset * 86_400_000).unwrap();
    TimeZone::UTC.to_datetime(at).date().to_string()
}

/// Group 50 of the friend 2, with the challenge 60.
fn detail(phone: &Phone, kind: &str) -> Value {
    json!({
        "id": user(50), "name": "Runners", "owner": person(2, "binh"), "isOwner": false,
        "members": [member(2, "binh")], "invited": [], "events": [],
        "challenges": [{ "id": user(60), "creator": person(2, "binh"), "title": "December", "kind": kind,
            "target": 10, "startDate": day(phone, -2), "endDate": day(phone, 2), "numbers": [], "canDelete": false }],
    })
}

fn lists() -> Value {
    let card = json!({ "id": user(50), "name": "Runners", "isOwner": false, "memberCount": 2 });
    json!({ "groups": [card], "invites": [], "declined": [] })
}

fn path(end: &str) -> String {
    format!("/groups/{}{end}", user(50))
}

async fn in_a_group() -> (Phone, MobileCore) {
    let (phone, core) = Phone::signed_in().await;
    phone.server.reply("GET /groups", 200, lists());
    phone.server.reply(&format!("GET {}", path("")), 200, detail(&phone, "WORKOUTS"));
    core.group_list().await.unwrap();
    core.group_get(group()).await.unwrap();
    (phone, core)
}

fn group<T: serde::de::DeserializeOwned>() -> T {
    req(json!({ "groupId": user(50) }))
}

fn gone(phone: &Phone) {
    phone.server.with(|s| s.replies.remove(&format!("GET {}", path(""))));
}

fn code(error: CoreError) -> (ErrorCode, String) {
    let error = IpcError::from(error);
    (error.code, error.fields.first().map_or("-".into(), |f| format!("{}/{}", f.field, f.reason)))
}

#[tokio::test]
async fn copies_of_groups_are_shown_offline_for_seven_days() {
    let (phone, core) = in_a_group().await;
    phone.server.cut().await;
    phone.clock.advance(7 * DAY - 60);
    let (view, all) = (core.group_get(group()).await.unwrap(), core.group_list().await.unwrap());
    assert!(view.saved_at_ms.is_some() && all.saved_at_ms.is_some());
    assert_eq!(view.group.name.as_deref(), Some("Runners"));
    phone.clock.advance(60);
    assert!(core.group_get(group()).await.unwrap_err().is_offline());
    assert!(core.group_list().await.unwrap_err().is_offline());
    assert!(phone.files_with("Runners").is_empty());
}

#[tokio::test]
async fn a_group_that_is_gone_leaves_no_copy() {
    let (phone, core) = in_a_group().await;
    // The challenge is gone, and the group is not.
    let delete = json!({ "groupId": user(50), "challengeId": user(60) });
    let error = code(core.challenge_delete(req(delete.clone())).await.unwrap_err());
    assert_eq!(error, (ErrorCode::NotFound, "item/gone".into()));
    assert!(!phone.files_with("Runners").is_empty());
    // Now the group too.
    gone(&phone);
    assert_eq!(
        code(core.challenge_delete(req(delete)).await.unwrap_err()),
        (ErrorCode::NotFound, "-".into())
    );
    assert!(phone.files_with("Runners").is_empty());

    for step in ["leave", "delete", "block", "remove friend", "delete content"] {
        let (phone, core) = in_a_group().await;
        phone.server.reply(&format!("DELETE {}", path("/membership")), 204, Value::Null);
        // Gone already: deleting a group is then done.
        phone.server.reply(
            &format!("PUT /blocks/{}", user(2)),
            200,
            json!({ "kind": "NONE", "isCloseFriend": false }),
        );
        phone.server.reply(
            &format!("DELETE /friends/{}", user(2)),
            200,
            json!({ "kind": "NONE", "isCloseFriend": false }),
        );
        match step {
            "leave" => core.group_leave(group()).await.unwrap(),
            "delete" => core.group_delete(group()).await.unwrap(),
            "block" => {
                core.set_blocked(req(json!({ "userId": user(2), "on": true }))).await.unwrap();
            }
            "remove friend" => {
                core.remove_friend(req(json!({ "userId": user(2) }))).await.unwrap();
            }
            _ => assert!(core.delete_content().await.unwrap()),
        }
        assert!(phone.files_with("Runners").is_empty(), "{step}");
    }
}

/// An answer that was only slower does not bring a group back that was left meanwhile.
#[tokio::test]
async fn a_slow_answer_brings_nothing_back() {
    let (phone, core) = in_a_group().await;
    phone.server.reply(&format!("DELETE {}", path("/membership")), 204, Value::Null);
    phone.server.fault(&format!("GET {}", path("")), Fault::SlowAnswer(300));
    let reading = tokio::spawn({
        let core = core.clone();
        async move { core.group_get(group()).await }
    });
    eventually("the slow request", async || phone.server.seen(&format!("GET {}", path(""))).len() == 2).await;
    core.group_leave(group()).await.unwrap();
    reading.await.unwrap().unwrap();
    assert!(phone.files_with("Runners").is_empty());
}

#[tokio::test]
async fn something_new_keeps_its_id_until_the_answer_is_known() {
    let (phone, core) = in_a_group().await;
    phone.server.reply("POST /groups", 201, detail(&phone, "WORKOUTS"));
    let create = async || core.group_create(req(json!({ "name": " Runners " }))).await;
    assert_eq!(refusal(core.group_create(req(json!({ "name": " " }))).await), "name/required");
    phone.server.fault("POST /groups", Fault::After);
    assert!(create().await.is_err());
    create().await.unwrap();
    create().await.unwrap();
    let ids: Vec<_> = phone.server.seen("POST /groups").iter().map(|s| s.body["id"].clone()).collect();
    assert_eq!((ids.len(), &ids[0], ids[1] == ids[2]), (3, &ids[1], false));

    let events = format!("POST {}", path("/events"));
    phone.server.reply(&events, 201, detail(&phone, "WORKOUTS"));
    let start = now(&phone).wall_ms + 3_600_000;
    let event = |title: &str, at: i64| {
        req(
            json!({ "groupId": user(50), "eventId": null, "title": title, "place": " ", "note": null, "startsAtMs": at }),
        )
    };
    phone.server.fault(&events, Fault::After);
    assert!(core.event_save(event("Run", start)).await.is_err());
    core.event_save(event("Other", start)).await.unwrap();
    core.event_save(event("Run", start)).await.unwrap();
    let seen = phone.server.seen(&events);
    assert_eq!((&seen[0].body["id"], seen[1].body["id"] == seen[0].body["id"]), (&seen[2].body["id"], false));
    assert_eq!(seen[0].body["place"], Value::Null);
    assert_eq!(
        refusal(core.event_save(event("Run", start - DAY as i64 * 1000)).await),
        "startsAt/outOfRange"
    );

    let goal = |start: i64, end: i64, target: u32| {
        req(json!({ "groupId": user(50), "title": "Goal", "kind": "WORKOUTS", "target": target,
            "startDate": day(&phone, start), "endDate": day(&phone, end) }))
    };
    let now = now(&phone);
    for (request, expected) in [
        (goal(-1, 3, 4), "startDate/outOfRange"),
        (goal(0, 92, 4), "endDate/outOfRange"),
        (goal(0, 3, 0), "target/outOfRange"),
    ] {
        assert_eq!(refusal(core.challenge_create(&now, request).await), expected);
    }
}

async fn record(
    core: &MobileCore,
    id: u128,
    day: &str,
    kind: &str,
    source: &str,
    ms: i64,
    distance: Option<f64>,
) {
    let superseded = (id >= 900).then(|| user(1000).to_string());
    sqlx::query(
        "INSERT INTO activity_sessions (id, activity_type, source, status, started_at_ms, ended_at_ms,
           utc_offset_minutes, local_date, active_ms, distance_m, superseded_by, created_at_ms, updated_at_ms)
         VALUES (?1, ?2, ?3, 'COMPLETED', 1000, 2000, 0, ?4, ?5, ?6, ?7, 1, 1)",
    )
    .bind(user(id).to_string())
    .bind(kind)
    .bind(source)
    .bind(day)
    .bind(ms)
    .bind(distance)
    .bind(superseded)
    .execute(core.account().unwrap().storage.writer())
    .await
    .unwrap();
}

/// The only number that leaves the phone: recorded here, within the days, and exactly as shown (N4, N5).
#[tokio::test]
async fn a_shared_number_is_the_one_that_was_shown() {
    let (phone, core) = in_a_group().await;
    let (today, before) = (day(&phone, 0), day(&phone, -3));
    record(&core, 1000, &before, "RUNNING", "TIMER", 60_000, Some(9_000.0)).await;
    record(&core, 101, &today, "RUNNING", "GPS", 90_000, Some(2_500.9)).await;
    record(&core, 102, &today, "RUNNING", "MANUAL", 89_999, None).await;
    record(&core, 103, &today, "GYM", "TIMER", 600_000, None).await;
    record(&core, 104, &today, "RUNNING", "HEALTH_CONNECT", 900_000, Some(8_000.0)).await;
    record(&core, 105, &today, "GYM", "HEALTH_CONNECT", 900_000, None).await;
    record(&core, 901, &today, "RUNNING", "HEALTH_CONNECT", 900_000, Some(8_000.0)).await;

    let challenge = json!({ "groupId": user(50), "challengeId": user(60) });
    let now = now(&phone);
    for (kind, expected) in
        [("WORKOUTS", (3, 2, 0)), ("ACTIVE_MINUTES", (12, 2, 0)), ("RUN_DISTANCE", (2_500, 1, 1))]
    {
        phone.server.reply(&format!("GET {}", path("")), 200, detail(&phone, kind));
        core.group_get(group()).await.unwrap();
        let preview = core.challenge_preview(&now, req(challenge.clone())).await.unwrap();
        let numbers = (preview.value, preview.left_out_imported, preview.without_distance);
        assert_eq!((numbers, preview.is_open), (expected, true), "{kind}");
    }
    let put = format!("PUT /challenges/{}/number", user(60));
    phone.server.reply(&put, 200, detail(&phone, "RUN_DISTANCE"));
    let share = |value: u32| req(json!({ "groupId": user(50), "challengeId": user(60), "value": value }));
    let error = code(core.challenge_share(&now, share(2_501)).await.unwrap_err());
    assert_eq!((error, phone.server.seen(&put).len()), ((ErrorCode::Conflict, "value/changed".into()), 0));
    core.challenge_share(&now, share(2_500)).await.unwrap();
    assert_eq!(phone.server.seen(&put)[0].body, json!({ "value": 2_500 }), "one number and nothing else");

    // It can be read without a connection, and is not possible without a copy.
    phone.server.cut().await;
    assert!(
        core.challenge_preview(&later(&now, 5 * 1440), req(challenge)).await.unwrap().is_open,
        "three days longer"
    );
    let unknown = json!({ "groupId": user(50), "challengeId": user(61) });
    assert_eq!(refusal(core.challenge_preview(&now, req(unknown)).await), "not found");
}

#[tokio::test]
async fn a_post_for_a_group_goes_only_there() {
    let (phone, core) = in_a_group().await;
    let publish = async |visibility: Option<&str>, group: Option<u128>| {
        let draft = phone.draft(&core).await.draft_id;
        let request = json!({ "draftId": draft, "caption": null, "visibility": visibility, "groupId": group.map(user) });
        core.publish(req(request)).await
    };
    assert_eq!(refusal(publish(Some("SELECTED_GROUP"), None).await), "groupId/required");
    assert_eq!(refusal(publish(Some("FRIENDS"), Some(50)).await), "groupId/invalid");
    assert_eq!(refusal(publish(None, Some(50)).await), "groupId/invalid");

    // The server refuses for good, and the same picture can be used again.
    phone.server.fault("POST /posts", Fault::Problem(422, "VALIDATION", "groupId", "notMember"));
    let post = publish(Some("SELECTED_GROUP"), Some(50)).await.unwrap();
    assert_eq!(
        (post.visibility, post.group.unwrap().name.as_deref()),
        (PostVisibility::SelectedGroup, Some("Runners"))
    );
    eventually("the refusal", async || core.pending_posts().await.unwrap()[0].state == UploadState::Failed)
        .await;
    let failed = core.pending_posts().await.unwrap().remove(0);
    assert_eq!(failed.error_key.as_deref(), Some("field.groupId.notMember"));
    // An app from before groups would read this row as a private post.
    let stored: String = sqlx::query_scalar("SELECT visibility FROM pending_uploads")
        .fetch_one(core.account().unwrap().storage.reader())
        .await
        .unwrap();
    assert_eq!(stored, "ONLY_ME");
    core.retry_post(req(json!({ "postId": post.post_id }))).await.unwrap();
    eventually("sent", async || core.pending_posts().await.unwrap().is_empty()).await;
    let sent = phone.server.seen("POST /posts");
    assert_eq!(sent[0].body, sent[1].body, "with the same picture");
    assert_eq!(
        (&sent[1].body["visibility"], &sent[1].body["groupId"]),
        (&json!("SELECTED_GROUP"), &json!(user(50)))
    );

    // The audience is named again on the phone, and can be changed like any other.
    let one = json!({ "postId": post.post_id });
    let shown = core.post(req(one.clone())).await.unwrap();
    assert_eq!(shown.visibility, Some(PostVisibility::SelectedGroup));
    let change = |to: &str, revision: i32| {
        req(json!({ "postId": post.post_id, "visibility": to, "privacyRevision": revision }))
    };
    phone.server.fault("PATCH /posts", Fault::After);
    let private = core.update_post(change("ONLY_ME", 1)).await.unwrap();
    assert_eq!(private.visibility, Some(PostVisibility::OnlyMe));
    // A lost answer to the wider choice: the phone asks until it is certain.
    phone.server.fault("PATCH /posts", Fault::After);
    let open = core.update_post(change("SELECTED_GROUP", 2)).await.unwrap();
    assert_eq!(open.visibility, Some(PostVisibility::SelectedGroup));
    let mine = json!({ "userId": user(1), "cursor": null });
    assert_eq!(
        core.posts_of(req(mine)).await.unwrap().items[0].visibility,
        Some(PostVisibility::SelectedGroup)
    );
    let setting = json!({ "defaultVisibility": "SELECTED_GROUP", "privacyRevision": 1 });
    assert_eq!(refusal(core.update_profile(req(setting)).await), "defaultVisibility/invalid");
}

#[tokio::test]
async fn an_invitation_is_answered_once() {
    let (phone, core) = in_a_group().await;
    let answer = |accept: bool| req(json!({ "groupId": user(50), "accept": accept }));
    phone.server.reply(&format!("POST {}", path("/accept")), 200, detail(&phone, "WORKOUTS"));
    core.group_answer(answer(true)).await.unwrap();
    // Taken back meanwhile: nothing to decline, and nothing to join.
    gone(&phone);
    core.group_answer(answer(false)).await.unwrap();
    phone.server.with(|s| s.replies.remove(&format!("POST {}", path("/accept"))));
    assert_eq!(refusal(core.group_answer(answer(true)).await), "not found");
}

#[tokio::test]
async fn notifications_are_not_saved() {
    let (phone, core) = Phone::signed_in().await;
    let item = json!({ "id": user(70), "kind": "GROUP_POST", "actor": person(2, "binh"), "targetId": user(50),
        "group": { "id": user(50), "name": "Secret runners" }, "title": null, "createdAtMs": 5, "isNew": true });
    phone.server.reply("GET /notifications", 200, json!({ "items": [item], "nextCursor": null }));
    phone.server.reply("GET /notifications/unread", 200, json!({ "count": 1 }));
    phone.server.reply("PUT /notifications/seen", 204, Value::Null);
    let page = core.notification_list(req(json!({ "cursor": null }))).await.unwrap();
    assert_eq!((page.items.len(), core.notification_unread().await.unwrap().count), (1, 1));
    core.notification_seen(req(json!({ "untilMs": 5 }))).await.unwrap();
    assert_eq!(phone.server.seen("PUT /notifications/seen")[0].body, json!({ "untilMs": 5 }));
    assert!(phone.files_with("Secret runners").is_empty());
}
