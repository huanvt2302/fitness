#![allow(clippy::unwrap_used, clippy::expect_used)]
mod common;

use std::sync::atomic::Ordering::SeqCst;

use common::{Phone, eventually, fake::Fault, sha256_hex, user};
use fitness_contracts::{ErrorCode, IpcError, PeopleFilter, PeopleRequest, SessionState};
use fitness_mobile_core::{BuildSettings, CoreError, IdentityError, MobileCore, Notice, runs::RunCommand};

fn friends() -> PeopleRequest {
    PeopleRequest { filter: PeopleFilter::Friends, cursor: None }
}

async fn state(core: &MobileCore) -> SessionState {
    core.app_status("1").await.unwrap().session
}

fn allow_list(phone: &Phone) {
    phone.server.reply("GET /people", 200, serde_json::json!({ "items": [], "nextCursor": null }));
}

fn ipc(error: CoreError) -> (ErrorCode, Vec<(String, String)>) {
    let error = IpcError::from(error);
    (error.code, error.fields.into_iter().map(|f| (f.field, f.reason)).collect())
}

fn field(name: &str, reason: &str) -> Vec<(String, String)> {
    vec![(name.into(), reason.into())]
}

#[tokio::test]
async fn a_person_signs_in_and_stays_signed_in_offline() {
    let phone = Phone::new().await;
    phone.server.add_profile(user(1), "an");
    let core = phone.start().await;
    assert_eq!(state(&core).await, SessionState::SignedOut);
    assert_eq!(core.sign_in_google().await.unwrap(), Some(SessionState::SignedIn));
    assert_eq!(*phone.diary.0.lock().unwrap(), ["opened 1"]);
    // Google saw only the hash of what the sign-in service got.
    let sent = phone.server.seen("POST /token?grant_type=id_token")[0].body.clone();
    assert_eq!(sent["provider"], "google");
    let nonce = sent["nonce"].as_str().unwrap();
    assert_eq!((nonce.len(), sha256_hex(nonce)), (64, phone.google.nonces.lock().unwrap()[0].clone()));

    phone.server.cut().await;
    drop(core);
    for _ in 0..3 {
        let core = phone.start().await;
        let status = core.app_status("1").await.unwrap();
        assert_eq!((status.session, status.schema_version), (SessionState::SignedIn, Some(14)));
        let profile = core.my_profile().await.unwrap();
        assert_eq!((profile.profile.username.as_str(), profile.saved_at_ms), ("an", Some(common::NOW)));
    }
}

#[tokio::test]
async fn closing_the_sheet_is_not_an_error() {
    let phone = Phone::new().await;
    let core = phone.start().await;
    phone.google_gives(Ok(None));
    assert_eq!(core.sign_in_google().await.unwrap(), None);
    phone.google_gives(Err(IdentityError::Unavailable));
    let error = ipc(core.sign_in_google().await.unwrap_err());
    assert_eq!(error, (ErrorCode::CapabilityUnavailable, field("google", "unavailable")));
    phone.google_gives(Err(IdentityError::Failed));
    assert_eq!(ipc(core.sign_in_google().await.unwrap_err()).0, ErrorCode::Internal);
    assert_eq!((state(&core).await, phone.active()), (SessionState::SignedOut, None));
}

#[tokio::test]
async fn failures_of_the_sign_in_service_leave_nothing_behind() {
    let phone = Phone::new().await;
    let core = phone.start().await;
    for (fault, code) in [
        (Fault::Auth(400, "bad_jwt"), ErrorCode::Unauthenticated),
        (Fault::Auth(403, "user_banned"), ErrorCode::Unauthenticated),
        (Fault::Busy(5), ErrorCode::RateLimited),
        (Fault::Before(503), ErrorCode::Offline),
        (Fault::Before(500), ErrorCode::Internal),
        (Fault::Before(302), ErrorCode::Internal),
    ] {
        phone.server.fault("POST /token", fault);
        assert_eq!(ipc(core.sign_in_google().await.unwrap_err()).0, code, "{fault:?}");
    }
    phone.server.cut().await;
    assert_eq!(ipc(core.sign_in_google().await.unwrap_err()).0, ErrorCode::Offline);
    assert_eq!((phone.active(), phone.vault.text().as_str()), (None, "{}"));
}

#[tokio::test]
async fn a_build_without_addresses_cannot_sign_in_but_works() {
    let phone = Phone::new().await;
    for settings in [
        BuildSettings::default(),
        BuildSettings { google_client_id: None, ..phone.settings() },
        BuildSettings { auth_url: Some("http://sign-in.example.test".into()), ..phone.settings() },
    ] {
        let core = MobileCore::open(phone.dir.path(), phone.clock.clone(), settings).await.unwrap();
        core.start(phone.platform()).await;
        assert_eq!(state(&core).await, SessionState::SignedOut);
        let error = ipc(core.sign_in_google().await.unwrap_err());
        assert_eq!(error, (ErrorCode::CapabilityUnavailable, field("signIn", "notConfigured")));
    }
}

#[tokio::test]
async fn the_new_profile_screen_needs_an_answer_of_the_api() {
    let phone = Phone::new().await;
    let core = phone.start().await;
    // A 404 from something in between says nothing about the profile.
    phone.server.fault("GET /me", Fault::Before(404));
    assert_eq!(core.sign_in_google().await.unwrap(), Some(SessionState::SignedIn));
    let changes = core.changes();
    assert_eq!(ipc(core.my_profile().await.unwrap_err()).0, ErrorCode::NotFound);
    assert!(changes.has_changed().unwrap());
    assert_eq!(state(&core).await, SessionState::NeedsProfile);
    // The answer is remembered offline.
    phone.server.cut().await;
    assert_eq!(state(&phone.start().await).await, SessionState::NeedsProfile);
}

#[tokio::test]
async fn many_requests_renew_the_session_once() {
    let (phone, core) = Phone::signed_in().await;
    allow_list(&phone);
    phone.clock.advance(3600 - 59);
    let tasks: Vec<_> = (0..20)
        .map(|_| {
            let core = core.clone();
            tokio::spawn(async move { core.list_people(friends()).await })
        })
        .collect();
    for task in tasks {
        task.await.unwrap().unwrap();
    }
    assert_eq!(phone.server.seen("POST /token?grant_type=refresh_token").len(), 1);
    // The new refresh token is the stored one.
    assert!(phone.vault.text().contains("refresh-2"), "saved");
}

#[tokio::test]
async fn a_refused_token_is_renewed_once() {
    let (phone, core) = Phone::signed_in().await;
    allow_list(&phone);
    phone.server.fault("GET /people", Fault::Problem(401, "UNAUTHENTICATED", "", ""));
    core.list_people(friends()).await.unwrap();
    let tokens: Vec<_> = phone.server.seen("GET /people").into_iter().map(|s| s.token.unwrap()).collect();
    assert_eq!(tokens, ["access-1", "access-2"]);
    // Refused again: an error, but the session stays.
    for _ in 0..2 {
        phone.server.fault("GET /people", Fault::Problem(401, "UNAUTHENTICATED", "", ""));
    }
    assert_eq!(ipc(core.list_people(friends()).await.unwrap_err()).0, ErrorCode::Unauthenticated);
    assert_eq!(state(&core).await, SessionState::SignedIn);
}

#[tokio::test]
async fn temporary_failures_do_not_end_a_session() {
    let (phone, core) = Phone::signed_in().await;
    allow_list(&phone);
    phone.clock.advance(3600);
    for (fault, code) in [
        (Fault::Before(500), ErrorCode::Internal),
        (Fault::Before(504), ErrorCode::Offline),
        (Fault::Busy(1), ErrorCode::RateLimited),
        (Fault::Auth(400, "validation_failed"), ErrorCode::Internal),
        (Fault::Auth(500, "unexpected_failure"), ErrorCode::Internal),
    ] {
        phone.server.fault("POST /token", fault);
        assert_eq!(ipc(core.list_people(friends()).await.unwrap_err()).0, code, "{fault:?}");
        assert_eq!(state(&core).await, SessionState::SignedIn);
    }
    core.list_people(friends()).await.unwrap();
}

#[tokio::test]
async fn an_ended_session_signs_out_and_keeps_records_and_unsent_posts() {
    for code in [
        "refresh_token_not_found",
        "refresh_token_already_used",
        "session_not_found",
        "session_expired",
        "user_not_found",
        "user_banned",
    ] {
        let (phone, core) = Phone::signed_in().await;
        phone.server.fault("POST /media/uploads", Fault::Before(500));
        let draft = phone.draft(&core).await;
        let request = fitness_contracts::PublishRequest {
            draft_id: draft.draft_id,
            caption: Some("unsent words".into()),
            visibility: None,
            group_id: None,
        };
        core.publish(request).await.unwrap();
        eventually("first try", async || !phone.server.seen("POST /media/uploads").is_empty()).await;
        phone.clock.advance(3600);
        phone.server.fault("POST /token", Fault::Auth(400, code));
        assert_eq!(ipc(core.my_profile().await.unwrap_err()).0, ErrorCode::Unauthenticated);
        assert_eq!(state(&core).await, SessionState::SignedOut);
        eventually("closed", async || core.account().is_none()).await;
        eventually("explained", async || core.changes().borrow().notice == Some(Notice::SessionEnded)).await;
        assert_eq!((phone.vault.text().as_str(), phone.active()), ("{}", None));
        assert_eq!(phone.files_with("\"username\"").len(), 0);
        // The same person signs in again, and the post is sent.
        assert_eq!(core.sign_in_google().await.unwrap(), Some(SessionState::SignedIn));
        eventually("sent", async || phone.server.with(|s| s.posts.len()) == 1).await;
    }
}

#[tokio::test]
async fn a_renewed_session_that_cannot_be_saved_is_not_used_or_lost() {
    let (phone, core) = Phone::signed_in().await;
    allow_list(&phone);
    phone.clock.advance(3600);
    phone.vault.broken.store(true, SeqCst);
    assert_eq!(ipc(core.list_people(friends()).await.unwrap_err()).0, ErrorCode::Storage);
    assert!(phone.server.seen("GET /people").is_empty());
    phone.vault.broken.store(false, SeqCst);
    core.list_people(friends()).await.unwrap();
    assert_eq!(phone.server.seen("POST /token?grant_type=refresh_token").len(), 1);
}

#[tokio::test]
async fn unreadable_secrets_do_not_sign_out() {
    let (phone, core) = Phone::signed_in().await;
    drop(core);
    phone.vault.broken.store(true, SeqCst);
    let core = phone.start().await;
    assert_eq!(ipc(core.app_status("1").await.unwrap_err()).0, ErrorCode::Storage);
    phone.vault.broken.store(false, SeqCst);
    assert_eq!(state(&core).await, SessionState::SignedIn);
}

#[tokio::test]
async fn an_account_in_deletion_signs_out() {
    // At sign-in nothing on the phone is touched.
    let phone = Phone::new().await;
    phone.server.with(|s| s.deleting.insert(user(1)));
    let core = phone.start().await;
    let error = ipc(core.sign_in_google().await.unwrap_err());
    assert_eq!(error, (ErrorCode::Conflict, field("account", "deleting")));
    assert_eq!((phone.active(), phone.google.forgotten.load(SeqCst)), (None, 1));
    assert_eq!(phone.server.with(|s| s.ended.clone()), ["access-1"]);

    // Requested on another phone. Other routes answer only 401.
    let (phone, core) = Phone::signed_in().await;
    phone.server.with(|s| s.deleting.insert(user(1)));
    assert!(core.search_people(fitness_contracts::SearchRequest { query: "binh".into() }).await.is_err());
    eventually("closed", async || core.account().is_none() && !phone.has_task()).await;
    assert_eq!(state(&core).await, SessionState::SignedOut);
    assert_eq!(core.changes().borrow().notice, Some(Notice::AccountDeleting));
    // Workouts on this phone are not removed from afar.
    assert!(phone.dir.path().join(format!("account-{}.db", user(1))).exists());
}

#[tokio::test]
async fn a_run_outlives_its_session_and_keeps_others_out() {
    let (phone, core) = Phone::signed_in().await;
    let account = core.account().unwrap();
    let run = account.runs.start(420, None).await.unwrap();
    phone.clock.advance(3600);
    phone.server.with(|s| s.refresh.clear());
    assert!(core.my_profile().await.is_err());
    assert_eq!(state(&core).await, SessionState::SignedOut);
    account.runs.append(run.session_id, &[]).await.unwrap();
    assert_eq!(phone.active(), Some(user(1).to_string()));

    phone.google_gives(Ok(Some(2)));
    let error = ipc(core.sign_in_google().await.unwrap_err());
    assert_eq!(error, (ErrorCode::Conflict, field("run", "unfinished")));
    assert_eq!(state(&core).await, SessionState::SignedOut);

    account.runs.command(run.session_id, RunCommand::Finish).await.unwrap();
    eventually("closed after the run", async || core.account().is_none()).await;
    assert_eq!(core.sign_in_google().await.unwrap(), Some(SessionState::NeedsProfile));
    assert_eq!(phone.active(), Some(user(2).to_string()));
}

#[tokio::test]
async fn the_same_person_can_return_during_a_run() {
    let (phone, core) = Phone::signed_in().await;
    let account = core.account().unwrap();
    let run = account.runs.start(420, None).await.unwrap();
    phone.clock.advance(3600);
    phone.server.with(|s| s.refresh.clear());
    assert!(core.my_profile().await.is_err());
    assert_eq!(core.sign_in_google().await.unwrap(), Some(SessionState::SignedIn));
    account.runs.command(run.session_id, RunCommand::Finish).await.unwrap();
    // Still open, and a new run can start.
    core.account().unwrap().runs.start(420, None).await.unwrap();
    phone.draft(&core).await;
}

#[tokio::test]
async fn signing_out_does_not_wait_for_a_slow_renewal() {
    let (phone, core) = Phone::signed_in().await;
    phone.clock.advance(3600);
    phone.server.fault("POST /token?grant_type=refresh_token", Fault::Slow(8_000));
    let started = std::time::Instant::now();
    core.sign_out().await.unwrap();
    assert!(started.elapsed().as_millis() < 7_000, "{:?}", started.elapsed());
    assert_eq!((state(&core).await, phone.vault.text().as_str()), (SessionState::SignedOut, "{}"));
    // The session that arrives too late is ended and not kept.
    eventually("ended", async || phone.server.with(|s| s.ended.clone()) == ["access-2"]).await;
    assert_eq!((state(&core).await, phone.vault.text().as_str()), (SessionState::SignedOut, "{}"));
}

#[tokio::test]
async fn confirming_during_a_slow_renewal_keeps_the_new_session() {
    let (phone, core) = Phone::signed_in().await;
    allow_list(&phone);
    phone.clock.advance(3600);
    phone.server.fault("POST /token?grant_type=refresh_token", Fault::Slow(300));
    let waiting = tokio::spawn({
        let core = core.clone();
        async move { core.list_people(friends()).await }
    });
    eventually("renewing", async || phone.server.seen("POST /token?grant_type=refresh").len() == 1).await;
    assert!(core.delete_content().await.unwrap());
    waiting.await.unwrap().unwrap();
    // The confirmed session answered it, and the renewed one was ended.
    assert_eq!(phone.server.seen("GET /people")[0].token.as_deref(), Some("access-2"));
    eventually("ended", async || phone.server.with(|s| s.ended.clone()) == ["access-3"]).await;
    assert!(phone.vault.text().contains("refresh-2"), "saved");
}
