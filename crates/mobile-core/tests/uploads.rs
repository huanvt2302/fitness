#![allow(clippy::unwrap_used, clippy::expect_used)]
mod common;

use common::{Phone, eventually, fake::Fault, user};
use fitness_contracts::{
    DraftRequest, ErrorCode, IpcError, PendingPost, PostRequest, PostVisibility, PublishRequest,
    SetAvatarRequest, UploadState,
};
use fitness_mobile_core::{CoreError, MobileCore};
use uuid::Uuid;

fn code(error: CoreError) -> ErrorCode {
    IpcError::from(error).code
}

async fn publish(phone: &Phone, core: &MobileCore, caption: Option<&str>) -> PendingPost {
    let draft_id = phone.draft(core).await.draft_id;
    core.publish(PublishRequest {
        draft_id,
        caption: caption.map(Into::into),
        visibility: None,
        group_id: None,
    })
    .await
    .unwrap()
}

fn posts(phone: &Phone) -> usize {
    phone.server.with(|s| s.posts.len())
}

async fn is_sent(core: &MobileCore) -> bool {
    core.pending_posts().await.unwrap().is_empty()
}

async fn state(core: &MobileCore) -> Option<(UploadState, Option<String>)> {
    core.pending_posts().await.unwrap().first().map(|p| (p.state, p.error_key.clone()))
}

/// Lets the delay pass and tries again.
async fn later(phone: &Phone, core: &MobileCore) {
    phone.clock.advance(16 * 60);
    core.resume().await;
}

fn drafts(phone: &Phone) -> usize {
    common::all_files(phone.dir.path()).iter().filter(|p| p.to_string_lossy().contains("drafts")).count()
}

#[tokio::test]
async fn a_post_is_sent_once_and_is_private_by_default() {
    let (phone, core) = Phone::signed_in().await;
    let post = publish(&phone, &core, Some("  morning run  ")).await;
    assert_eq!((post.visibility, post.state), (PostVisibility::OnlyMe, UploadState::Waiting));
    assert_eq!(post.caption.as_deref(), Some("morning run"));
    eventually("sent", async || is_sent(&core).await).await;
    let sent = &phone.server.seen("POST /posts")[0].body;
    assert_eq!(sent["visibility"], "ONLY_ME");
    assert_eq!(sent["id"], post.post_id.to_string());
    // The signed address gets the file and no token.
    let upload = &phone.server.seen("PUT /files/uploads")[0];
    assert_eq!(upload.token, None);
    assert_eq!(phone.server.with(|s| s.files.values().next().unwrap().clone()), common::JPEG);
    assert_eq!(drafts(&phone), 0);
    // A late second tap gets the published post.
    let again = PublishRequest { draft_id: post.post_id, caption: None, visibility: None, group_id: None };
    assert_eq!(core.publish(again).await.unwrap().state, UploadState::Published);
    assert_eq!(posts(&phone), 1);
}

/// The answer describes the post as it was saved, however fast it is sent in the meantime.
#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn publishing_and_trying_again_always_answer_with_a_waiting_post() {
    let (phone, core) = Phone::signed_in().await;
    for _ in 0..100 {
        assert_eq!(publish(&phone, &core, None).await.state, UploadState::Waiting);
    }
    eventually("sent", async || is_sent(&core).await).await;
    for _ in 0..30 {
        phone.server.fault("POST /media/uploads", Fault::Problem(422, "VALIDATION", "file", "notAnImage"));
        let post_id = publish(&phone, &core, None).await.post_id;
        eventually("failed", async || state(&core).await.is_some_and(|s| s.0 == UploadState::Failed)).await;
        assert_eq!(core.retry_post(PostRequest { post_id }).await.unwrap().state, UploadState::Waiting);
        eventually("sent", async || is_sent(&core).await).await;
    }
    assert_eq!((posts(&phone), drafts(&phone)), (130, 0));
}

/// The picture of a post goes just before its row. A stop between the two must not bring the post back, show it
/// as failed, or leave its text on the phone.
#[tokio::test]
async fn a_post_that_was_settled_before_a_stop_is_forgotten() {
    let (phone, core) = Phone::signed_in().await;
    phone.server.cut().await;
    let settled = publish(&phone, &core, Some("settled words")).await.post_id;
    let waiting = publish(&phone, &core, None).await.post_id;
    eventually("tried", async || {
        let posts = core.pending_posts().await.unwrap();
        posts.len() == 2 && posts.iter().all(|p| p.state == UploadState::Waiting)
    })
    .await;
    core.account().unwrap().storage.close().await;
    drop(core);
    let files = common::all_files(phone.dir.path());
    let file = files.iter().find(|p| p.ends_with(format!("drafts/{settled}.jpg"))).unwrap();
    std::fs::remove_file(file).unwrap();
    let core = phone.start().await;
    let left: Vec<_> = core.pending_posts().await.unwrap().into_iter().map(|p| p.post_id).collect();
    assert_eq!((left, drafts(&phone)), (vec![waiting], 1));
    phone.server.connect().await;
    later(&phone, &core).await;
    eventually("sent", async || is_sent(&core).await).await;
    assert_eq!((posts(&phone), drafts(&phone)), (1, 0));

    // The other way round: a picture whose row is gone.
    let left_behind = file.parent().unwrap().join(format!("{settled}.jpg"));
    drop(core);
    std::fs::write(&left_behind, common::JPEG).unwrap();
    let _core = phone.start().await;
    assert_eq!(drafts(&phone), 0);
}

#[tokio::test]
async fn quick_taps_create_one_post() {
    let (phone, core) = Phone::signed_in().await;
    let draft_id = phone.draft(&core).await.draft_id;
    let request =
        PublishRequest { draft_id, caption: None, visibility: Some(PostVisibility::Friends), group_id: None };
    let taps = (0..10).map(|_| {
        let (core, request) = (core.clone(), request.clone());
        tokio::spawn(async move { core.publish(request).await })
    });
    for tap in taps.collect::<Vec<_>>() {
        assert_eq!(tap.await.unwrap().unwrap().post_id, draft_id);
    }
    eventually("sent", async || is_sent(&core).await).await;
    assert_eq!((posts(&phone), phone.server.seen("POST /posts").len()), (1, 1));
}

#[tokio::test]
async fn a_lost_answer_at_any_step_gives_one_post() {
    for step in ["POST /media/uploads", "PUT /files", "POST /media/", "POST /posts"] {
        for fault in [Fault::After, Fault::Before(502), Fault::Before(500), Fault::Busy(3)] {
            let (phone, core) = Phone::signed_in().await;
            // "POST /media/" would also match the first step.
            let target = if step == "POST /media/" { None } else { Some(step) };
            if let Some(step) = target {
                phone.server.fault(step, fault);
            } else {
                phone.server.fault("POST /media/uploads", Fault::Slow(0));
                phone.server.fault("POST /media/", fault);
            }
            publish(&phone, &core, None).await;
            eventually("tried", async || {
                phone.server.with(|s| s.faults.is_empty())
                    && matches!(state(&core).await, Some((UploadState::Waiting, None)))
            })
            .await;
            // Half of the time the app is killed as well.
            let core = if fault == Fault::After { phone.start().await } else { core };
            later(&phone, &core).await;
            eventually("sent", async || is_sent(&core).await).await;
            assert_eq!(posts(&phone), 1, "{step} {fault:?}");
        }
    }
}

#[tokio::test]
async fn a_post_waits_for_the_connection_and_survives_a_restart() {
    let (phone, core) = Phone::signed_in().await;
    phone.server.cut().await;
    let post = publish(&phone, &core, Some("offline")).await;
    // It waits before the first try too. Only a next time shows that the try is over. Otherwise the app would go
    // on sending beside the one that is started below, which a real stop does not allow.
    let account = core.account().unwrap();
    eventually("tried", async || {
        let next = sqlx::query_scalar("SELECT next_attempt_ms FROM pending_uploads");
        let next: Option<i64> = next.fetch_one(account.storage.reader()).await.unwrap();
        next.is_some() && state(&core).await.unwrap().0 == UploadState::Waiting
    })
    .await;
    drop((core, account));
    let core = phone.start().await;
    assert_eq!(core.pending_posts().await.unwrap()[0].post_id, post.post_id);
    assert_eq!(core.picture(&format!("/draft/{}", post.post_id)).await.unwrap(), common::JPEG);
    phone.server.connect().await;
    // Any successful request shows that the connection is back.
    eventually("sent", async || {
        let _ = core.my_profile().await;
        is_sent(&core).await
    })
    .await;
    assert_eq!(posts(&phone), 1);
}

#[tokio::test]
async fn the_wait_that_the_server_asks_for_is_kept() {
    let (phone, core) = Phone::signed_in().await;
    phone.server.fault("POST /posts", Fault::Busy(3000));
    publish(&phone, &core, None).await;
    eventually("tried", async || phone.server.seen("POST /posts").len() == 1).await;
    eventually("waits", async || state(&core).await.unwrap().0 == UploadState::Waiting).await;
    later(&phone, &core).await;
    tokio::time::sleep(std::time::Duration::from_millis(150)).await;
    assert_eq!(phone.server.seen("POST /posts").len(), 1);
    phone.clock.advance(2100);
    core.resume().await;
    eventually("sent", async || is_sent(&core).await).await;
}

/// Too many pictures wait on the server (C6). This is no final answer, unlike other codes with the same status.
#[tokio::test]
async fn a_busy_server_at_either_step_of_the_upload_only_delays_the_post() {
    // Picture IDs start with a zero, so the second one is the check after the upload.
    for step in ["POST /media/uploads", "POST /media/0"] {
        let (phone, core) = Phone::signed_in().await;
        phone.server.fault(step, Fault::Problem(503, "RATE_LIMITED", "", ""));
        publish(&phone, &core, Some("kept")).await;
        eventually("tried", async || {
            phone.server.with(|s| s.faults.is_empty())
                && matches!(state(&core).await, Some((UploadState::Waiting, None)))
        })
        .await;
        assert_eq!(posts(&phone), 0, "{step}");
        later(&phone, &core).await;
        eventually("sent", async || is_sent(&core).await).await;
        assert_eq!((posts(&phone), drafts(&phone)), (1, 0), "{step}");
        assert_eq!(phone.server.with(|s| s.posts[0]["caption"].clone()), "kept");
    }
}

#[tokio::test]
async fn a_picture_that_the_server_forgot_is_uploaded_once_more() {
    let (phone, core) = Phone::signed_in().await;
    phone.server.fault("POST /posts", Fault::Problem(422, "VALIDATION", "mediaIds", "notReady"));
    publish(&phone, &core, None).await;
    eventually("sent", async || is_sent(&core).await).await;
    let ids: Vec<_> = phone.server.seen("POST /media/uploads").iter().map(|s| s.body["id"].clone()).collect();
    assert!(ids.len() == 2 && ids[0] != ids[1]);
    // Twice in a row is a failure that waiting does not solve.
    for _ in 0..2 {
        phone.server.fault("POST /posts", Fault::Problem(422, "VALIDATION", "mediaIds", "notReady"));
    }
    let post = publish(&phone, &core, Some("kept")).await;
    eventually("failed", async || state(&core).await.is_some_and(|s| s.0 == UploadState::Failed)).await;
    assert_eq!(state(&core).await.unwrap().1.as_deref(), Some("field.mediaIds.notReady"));
    let retried = core.retry_post(PostRequest { post_id: post.post_id }).await.unwrap();
    assert_eq!((retried.caption.as_deref(), retried.error_key), (Some("kept"), None));
    eventually("sent", async || is_sent(&core).await).await;
    assert_eq!(posts(&phone), 2);
}

#[tokio::test]
async fn failures_that_waiting_cannot_solve_are_shown() {
    for (fault, key) in [
        (Fault::Problem(503, "CAPABILITY_UNAVAILABLE", "", ""), "error.capabilityUnavailable"),
        (Fault::Problem(413, "VALIDATION", "", ""), "field.file.tooLarge"),
        (Fault::Problem(422, "VALIDATION", "file", "notAnImage"), "field.file.notAnImage"),
        (Fault::Problem(403, "NOT_FOUND", "", ""), "error.notFound"),
    ] {
        let (phone, core) = Phone::signed_in().await;
        phone.server.fault("POST /media/uploads", fault);
        publish(&phone, &core, None).await;
        eventually("failed", async || state(&core).await.unwrap().0 == UploadState::Failed).await;
        assert_eq!(state(&core).await.unwrap().1.as_deref(), Some(key));
        later(&phone, &core).await;
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        assert_eq!(phone.server.seen("POST /media/uploads").len(), 1);
        assert_eq!(drafts(&phone), 1);
    }
}

#[tokio::test]
async fn a_picture_refused_after_the_upload_gets_a_new_id_when_tried_again() {
    for (fault, key) in [
        (Fault::Problem(422, "VALIDATION", "file", "notAnImage"), "field.file.notAnImage"),
        (Fault::Problem(413, "VALIDATION", "", ""), "field.file.tooLarge"),
    ] {
        let (phone, core) = Phone::signed_in().await;
        // Picture IDs start with a zero, so this is the check after the upload.
        phone.server.fault("POST /media/0", fault);
        let post = publish(&phone, &core, None).await;
        eventually("failed", async || state(&core).await.unwrap().0 == UploadState::Failed).await;
        assert_eq!(state(&core).await.unwrap().1.as_deref(), Some(key));
        core.retry_post(PostRequest { post_id: post.post_id }).await.unwrap();
        eventually("sent", async || is_sent(&core).await).await;
        let seen = phone.server.seen("POST /media/uploads");
        assert!(seen.len() == 2 && seen[0].body["id"] != seen[1].body["id"]);
    }
}

#[tokio::test]
async fn a_post_deleted_elsewhere_does_not_come_back() {
    let (phone, core) = Phone::signed_in().await;
    phone.server.fault("POST /posts", Fault::After);
    let post = publish(&phone, &core, None).await;
    eventually("tried", async || phone.server.seen("POST /posts").len() == 1).await;
    eventually("waits", async || state(&core).await.unwrap().0 == UploadState::Waiting).await;
    phone.server.with(|s| {
        s.posts.clear();
        s.gone.insert(post.post_id.to_string());
    });
    later(&phone, &core).await;
    eventually("dropped", async || is_sent(&core).await).await;
    assert_eq!((posts(&phone), drafts(&phone)), (0, 0));

    // The same, deleted on this phone.
    phone.server.fault("POST /posts", Fault::After);
    let post = publish(&phone, &core, None).await;
    eventually("tried", async || phone.server.with(|s| s.faults.is_empty())).await;
    core.delete_post(PostRequest { post_id: post.post_id }).await.unwrap();
    core.delete_post(PostRequest { post_id: post.post_id }).await.unwrap();
    later(&phone, &core).await;
    assert!(is_sent(&core).await);
    assert_eq!(posts(&phone), 0);
}

#[tokio::test]
async fn cancelling_works_offline_if_the_server_cannot_know_the_post() {
    let (phone, core) = Phone::signed_in().await;
    phone.server.cut().await;
    let post = publish(&phone, &core, Some("cancelled words")).await;
    core.cancel_post(PostRequest { post_id: post.post_id }).await.unwrap();
    assert!(is_sent(&core).await && drafts(&phone) == 0);
    assert_eq!(
        code(core.cancel_post(PostRequest { post_id: post.post_id }).await.unwrap_err()),
        ErrorCode::NotFound
    );
    phone.server.connect().await;
    later(&phone, &core).await;
    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    assert_eq!(posts(&phone), 0);
}

#[tokio::test]
async fn cancelling_a_post_the_server_may_have_deletes_it_there_first() {
    let (phone, core) = Phone::signed_in().await;
    phone.server.fault("POST /posts", Fault::After);
    let post = publish(&phone, &core, None).await;
    eventually("tried", async || phone.server.seen("POST /posts").len() == 1).await;
    eventually("waits", async || state(&core).await.unwrap().0 == UploadState::Waiting).await;
    assert_eq!(posts(&phone), 1);
    let request = PostRequest { post_id: post.post_id };
    phone.server.cut().await;
    assert_eq!(code(core.cancel_post(request.clone()).await.unwrap_err()), ErrorCode::Offline);
    // It is not sent any more, and the person can try to cancel again.
    assert_eq!(state(&core).await.unwrap(), (UploadState::Failed, Some("error.offline".into())));
    phone.server.connect().await;
    later(&phone, &core).await;
    core.cancel_post(request).await.unwrap();
    assert_eq!((posts(&phone), is_sent(&core).await), (0, true));
}

/// Stopped and released again while its picture is still on the way, as when deleting all content is refused.
#[tokio::test]
async fn a_post_that_waits_again_during_its_transfer_is_not_lost() {
    let (phone, core) = Phone::signed_in().await;
    phone.server.fault("PUT /files", Fault::Slow(200));
    publish(&phone, &core, Some("kept")).await;
    eventually("transfer", async || phone.server.seen("PUT /files").len() == 1).await;
    sqlx::query("UPDATE pending_uploads SET state = 'WAITING'")
        .execute(core.account().unwrap().storage.writer())
        .await
        .unwrap();
    eventually("sent", async || is_sent(&core).await).await;
    assert_eq!((posts(&phone), drafts(&phone)), (1, 0));
}

#[tokio::test]
async fn cancelling_stops_a_running_transfer() {
    let (phone, core) = Phone::signed_in().await;
    phone.server.fault("PUT /files", Fault::Slow(60_000));
    let post = publish(&phone, &core, None).await;
    eventually("transfer", async || phone.server.seen("PUT /files").len() == 1).await;
    let cancel = core.cancel_post(PostRequest { post_id: post.post_id });
    tokio::time::timeout(std::time::Duration::from_secs(5), cancel).await.unwrap().unwrap();
    assert!(is_sent(&core).await);
    eventually("unused picture", async || !phone.server.seen("DELETE /media/").is_empty()).await;
    assert!(phone.server.seen("POST /posts").is_empty());
}

#[tokio::test]
async fn an_old_post_that_may_exist_is_given_up() {
    let (phone, core) = Phone::signed_in().await;
    phone.server.fault("POST /posts", Fault::After);
    let post = publish(&phone, &core, None).await;
    eventually("tried", async || phone.server.seen("POST /posts").len() == 1).await;
    eventually("waits", async || state(&core).await.unwrap().0 == UploadState::Waiting).await;
    phone.clock.advance(31 * 24 * 60 * 60);
    core.resume().await;
    eventually("given up", async || state(&core).await.unwrap().0 == UploadState::Failed).await;
    assert_eq!(
        code(core.retry_post(PostRequest { post_id: post.post_id }).await.unwrap_err()),
        ErrorCode::NotFound
    );
    assert_eq!(phone.server.seen("POST /posts").len(), 1);
}

#[tokio::test]
async fn drafts_are_checked_and_cleaned() {
    let (phone, core) = Phone::signed_in().await;
    let file = phone.dir.path().join("prepared.jpg");
    let with_place = [&common::JPEG[..2], b"\xFF\xE1\0\x0eExif\0\0place", &common::JPEG[2..]].concat();
    for bad in [&b"not a picture"[..], &with_place, b""] {
        std::fs::write(&file, bad).unwrap();
        let error = IpcError::from(core.accept_picture(&file).await.unwrap_err());
        assert_eq!((error.code, error.fields[0].reason.as_str()), (ErrorCode::Validation, "notAnImage"));
        assert!(!file.exists() && drafts(&phone) == 0);
    }
    let draft = phone.draft(&core).await;
    assert_eq!((draft.width, draft.height), (40, 30));
    assert!(!file.exists());
    core.discard_draft(DraftRequest { draft_id: draft.draft_id }).await.unwrap();
    core.discard_draft(DraftRequest { draft_id: draft.draft_id }).await.unwrap();
    assert_eq!(drafts(&phone), 0);

    // Too long a caption is refused before anything is saved, and the draft stays.
    let draft_id = phone.draft(&core).await.draft_id;
    let long = PublishRequest { draft_id, caption: Some("x".repeat(1001)), visibility: None, group_id: None };
    assert_eq!(IpcError::from(core.publish(long).await.unwrap_err()).fields[0].reason, "tooLong");
    assert!(is_sent(&core).await && drafts(&phone) == 1);
    let unknown = PublishRequest { draft_id: Uuid::nil(), caption: None, visibility: None, group_id: None };
    assert_eq!(code(core.publish(unknown).await.unwrap_err()), ErrorCode::NotFound);

    // A draft that was never published is gone after a restart, a waiting one is not.
    phone.server.cut().await;
    let waiting = publish(&phone, &core, None).await;
    let error = core.discard_draft(DraftRequest { draft_id: waiting.post_id }).await.unwrap_err();
    assert_eq!(code(error), ErrorCode::Conflict);
    drop(core);
    phone.open().await;
    assert_eq!(drafts(&phone), 1);
}

#[tokio::test]
async fn a_profile_picture_is_uploaded_and_its_draft_deleted() {
    let (phone, core) = Phone::signed_in().await;
    let draft_id = Some(phone.draft(&core).await.draft_id);
    phone.server.fault("POST /media/uploads", Fault::Problem(413, "VALIDATION", "", ""));
    let error = IpcError::from(core.set_avatar(SetAvatarRequest { draft_id }).await.unwrap_err());
    assert_eq!((error.fields[0].field.as_str(), error.fields[0].reason.as_str()), ("file", "tooLarge"));
    phone.server.fault("PUT /me/avatar", Fault::Before(500));
    assert!(core.set_avatar(SetAvatarRequest { draft_id }).await.is_err());
    assert_eq!(drafts(&phone), 1);
    let profile = core.set_avatar(SetAvatarRequest { draft_id }).await.unwrap();
    assert!(profile.avatar_version.is_some() && drafts(&phone) == 0);
    assert_eq!(code(core.set_avatar(SetAvatarRequest { draft_id }).await.unwrap_err()), ErrorCode::NotFound);
    phone.server.reply("DELETE /me/avatar", 200, common::fake::profile(user(1), "an"));
    assert_eq!(core.set_avatar(SetAvatarRequest { draft_id: None }).await.unwrap().avatar_version, None);
}

#[tokio::test]
async fn several_waiting_posts_keep_their_delays() {
    // An outage in the middle of the way: some requests work, and others do not.
    for (step, status) in [("POST /posts", 502), ("POST /media/0", 504)] {
        let (phone, core) = Phone::signed_in().await;
        phone.server.with(|s| s.faults = vec![(step.into(), Fault::Before(status)); 1000]);
        for _ in 0..3 {
            publish(&phone, &core, None).await;
        }
        eventually("tried", async || phone.server.seen(step).len() >= 3).await;
        for _ in 0..5 {
            // What the interface asks in the meantime works, and is no reason to hurry either.
            core.my_profile().await.unwrap();
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        assert_eq!((phone.server.seen(step).len(), phone.server.seen("PUT /files").len()), (3, 3), "{step}");
        phone.server.with(|s| s.faults.clear());
        later(&phone, &core).await;
        eventually("sent", async || is_sent(&core).await).await;
        assert_eq!(posts(&phone), 3);
    }
}
