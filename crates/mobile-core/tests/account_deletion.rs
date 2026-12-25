#![allow(clippy::unwrap_used, clippy::expect_used)]
mod common;

use std::path::PathBuf;

use common::{
    Phone, all_files, eventually,
    fake::{Fault, post},
    user,
};
use fitness_contracts::{
    AppEvent, ErrorCode, IpcError, PageRequest, PublishRequest, SessionState, UploadState,
};
use fitness_mobile_core::{CoreError, IdentityError, MobileCore, Notice, Storage};
use serde_json::json;

fn ipc(error: CoreError) -> (ErrorCode, String) {
    let error = IpcError::from(error);
    (error.code, error.fields.first().map(|f| format!("{}/{}", f.field, f.reason)).unwrap_or_default())
}

/// The person is told that the account may be gone already.
fn maybe_deleted() -> (ErrorCode, String) {
    (ErrorCode::Offline, "account/maybeDeleted".into())
}

async fn state(core: &MobileCore) -> SessionState {
    core.app_status("1").await.unwrap().session
}

fn files_of(phone: &Phone, n: u128) -> Vec<PathBuf> {
    let id = user(n).to_string();
    all_files(phone.dir.path()).into_iter().filter(|p| p.to_string_lossy().contains(&id)).collect()
}

fn requests(phone: &Phone) -> usize {
    phone.server.seen("POST /me/deletion").len()
}

fn task(phone: &Phone, step: &str) {
    let task = json!({ "account": user(1), "step": step }).to_string();
    std::fs::write(phone.dir.path().join("unfinished-task"), task).unwrap();
}

#[tokio::test]
async fn an_accepted_deletion_removes_only_this_account() {
    let (phone, core) = Phone::signed_in().await;
    Storage::open(phone.dir.path(), user(2)).await.unwrap().close().await;
    phone.draft(&core).await;
    assert!(core.delete_account().await.unwrap());
    // Google was asked again, and the new session was used.
    assert_eq!(phone.google.nonces.lock().unwrap().len(), 2);
    assert_eq!(phone.server.seen("POST /me/deletion")[0].token.as_deref(), Some("access-2"));
    assert_eq!(files_of(&phone, 1), Vec::<PathBuf>::new());
    assert!(!files_of(&phone, 2).is_empty());
    assert_eq!((phone.vault.text().as_str(), phone.active(), phone.has_task()), ("{}", None, false));
    assert_eq!(state(&core).await, SessionState::SignedOut);
    assert_eq!(*phone.diary.0.lock().unwrap(), ["opened 1", "closed 1"]);
}

#[tokio::test]
async fn nothing_is_sent_without_a_fresh_confirmation() {
    let (phone, core) = Phone::signed_in().await;
    phone.google_gives(Ok(None));
    assert!(!core.delete_account().await.unwrap());
    assert!(!core.delete_content().await.unwrap());
    phone.google_gives(Err(IdentityError::Unavailable));
    assert_eq!(ipc(core.delete_account().await.unwrap_err()).1, "google/unavailable");
    // Another Google account.
    phone.google_gives(Ok(Some(2)));
    for result in [core.delete_account().await, core.delete_content().await] {
        assert_eq!(ipc(result.unwrap_err()), (ErrorCode::Conflict, "google/otherAccount".into()));
    }
    assert_eq!(phone.server.with(|s| s.ended.clone()), ["access-2", "access-3"]);
    // An unfinished run stops it before Google is asked.
    phone.google_gives(Ok(Some(1)));
    core.account().unwrap().runs.start(420, None).await.unwrap();
    let asked = phone.google.nonces.lock().unwrap().len();
    assert_eq!(ipc(core.delete_account().await.unwrap_err()), (ErrorCode::Conflict, "run/unfinished".into()));
    assert_eq!(phone.google.nonces.lock().unwrap().len(), asked);
    assert_eq!((requests(&phone), phone.server.seen("DELETE /me/content").len()), (0, 0));
    assert_eq!(state(&core).await, SessionState::SignedIn);
}

#[tokio::test]
async fn a_request_that_never_left_is_not_repeated() {
    let (phone, core) = Phone::signed_in().await;
    phone.server.cut().await;
    assert_eq!(ipc(core.delete_account().await.unwrap_err()), (ErrorCode::Offline, String::new()));
    assert!(!phone.has_task());
    phone.server.connect().await;
    let core = phone.start().await;
    core.my_profile().await.unwrap();
    assert_eq!((requests(&phone), state(&core).await), (0, SessionState::SignedIn));
}

#[tokio::test]
async fn a_refusal_deletes_nothing() {
    let (phone, core) = Phone::signed_in().await;
    phone.server.fault("POST /me/deletion", Fault::Problem(403, "UNAUTHENTICATED", "", ""));
    let error = ipc(core.delete_account().await.unwrap_err());
    assert_eq!(error, (ErrorCode::Unauthenticated, "account/notDeleted".into()));
    assert!(!phone.has_task() && !files_of(&phone, 1).is_empty());
    // The account stays usable.
    core.account().unwrap().runs.start(420, None).await.unwrap();
}

#[tokio::test]
async fn a_lost_answer_is_settled_by_asking_again() {
    // The server had accepted.
    let (phone, core) = Phone::signed_in().await;
    phone.server.fault("POST /me/deletion", Fault::After);
    assert_eq!(ipc(core.delete_account().await.unwrap_err()), maybe_deleted());
    assert!(phone.has_task() && !files_of(&phone, 1).is_empty());
    drop(core);
    let core = phone.start().await;
    eventually("erased", async || files_of(&phone, 1).is_empty() && !phone.has_task()).await;
    assert_eq!(state(&core).await, SessionState::SignedOut);

    // The server had not received it. A renewed session is not a recent sign-in.
    let (phone, core) = Phone::signed_in().await;
    phone.server.fault("POST /me/deletion", Fault::Before(502));
    assert_eq!(ipc(core.delete_account().await.unwrap_err()), maybe_deleted());
    drop(core);
    let core = phone.start().await;
    eventually("refused", async || !phone.has_task()).await;
    eventually("said", async || core.changes().borrow().notice == Some(Notice::DeletionRefused)).await;
    assert_eq!((requests(&phone), state(&core).await), (2, SessionState::SignedIn));
    assert!(!files_of(&phone, 1).is_empty());
}

#[tokio::test]
async fn other_failures_keep_the_data_and_the_question() {
    let (phone, core) = Phone::signed_in().await;
    for fault in [Fault::Before(500), Fault::Busy(9), Fault::Before(404)] {
        phone.server.fault("POST /me/deletion", fault);
        assert_eq!(ipc(core.delete_account().await.unwrap_err()), maybe_deleted(), "{fault:?}");
        assert!(phone.has_task() && !files_of(&phone, 1).is_empty());
    }
    // The answer that the account is being deleted settles it too.
    phone.server.with(|s| s.deleting.insert(user(1)));
    let _ = core.my_profile().await;
    eventually("erased", async || files_of(&phone, 1).is_empty() && !phone.has_task()).await;
}

#[tokio::test]
async fn cleaning_is_finished_without_a_connection() {
    let (phone, core) = Phone::signed_in().await;
    drop(core);
    phone.server.cut().await;
    task(&phone, "DELETION_ACCEPTED");
    let core = phone.open().await;
    assert!(core.account().is_none() && files_of(&phone, 1).is_empty());
    core.start(phone.platform()).await;
    assert_eq!((phone.vault.text().as_str(), phone.has_task()), ("{}", false));
    assert_eq!(state(&core).await, SessionState::SignedOut);
}

#[tokio::test]
async fn a_new_sign_in_never_continues_an_old_deletion() {
    let (phone, core) = Phone::signed_in().await;
    drop(core);
    // The session ended while the answer was unknown.
    task(&phone, "DELETION_SENT");
    phone.server.with(|s| s.refresh.clear());
    let core = phone.start().await;
    eventually("signed out", async || state(&core).await == SessionState::SignedOut).await;
    core.sign_in_google().await.unwrap();
    core.resume().await;
    core.my_profile().await.unwrap();
    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    assert_eq!((requests(&phone), state(&core).await), (0, SessionState::SignedIn));
}

async fn waiting_post(phone: &Phone, core: &MobileCore) {
    phone.server.fault("POST /media/uploads", Fault::Before(500));
    let draft_id = phone.draft(core).await.draft_id;
    core.publish(PublishRequest { draft_id, caption: None, visibility: None, group_id: None }).await.unwrap();
    eventually("tried", async || phone.server.with(|s| s.faults.is_empty())).await;
}

#[tokio::test]
async fn deleting_content_also_drops_waiting_posts() {
    let (phone, core) = Phone::signed_in().await;
    phone.server.with(|s| s.posts.push(post(&user(8).to_string(), user(1), &user(9).to_string(), "old")));
    core.feed(PageRequest::default()).await.unwrap();
    waiting_post(&phone, &core).await;

    // Refused: everything is as before, and the post is sent later.
    phone.server.fault("DELETE /me/content", Fault::Problem(403, "UNAUTHENTICATED", "", ""));
    assert_eq!(ipc(core.delete_content().await.unwrap_err()).0, ErrorCode::Unauthenticated);
    assert_eq!(core.pending_posts().await.unwrap().len(), 1);

    // Unknown result: the post is held until the person decides.
    phone.server.fault("DELETE /me/content", Fault::After);
    assert_eq!(ipc(core.delete_content().await.unwrap_err()), content_maybe_deleted());
    let held = core.pending_posts().await.unwrap();
    assert!(held.iter().all(|post| post.state == UploadState::Failed));

    assert!(core.delete_content().await.unwrap());
    assert!(core.pending_posts().await.unwrap().is_empty());
    phone.clock.advance(3000);
    core.resume().await;
    core.my_profile().await.unwrap();
    phone.server.cut().await;
    assert_eq!(ipc(core.feed(PageRequest::default()).await.unwrap_err()).0, ErrorCode::Offline);
    assert_eq!(state(&core).await, SessionState::SignedIn);
    assert_eq!(phone.server.with(|s| s.posts.len()), 0);
}

fn content_maybe_deleted() -> (ErrorCode, String) {
    (ErrorCode::Offline, "content/maybeDeleted".into())
}

#[tokio::test]
async fn an_unclear_answer_about_the_content_is_said_and_holds_waiting_posts() {
    for fault in
        [Fault::After, Fault::Before(502), Fault::Before(500), Fault::Problem(500, "INTERNAL", "", "")]
    {
        let (phone, core) = Phone::signed_in().await;
        waiting_post(&phone, &core).await;
        phone.server.fault("DELETE /me/content", fault);
        assert_eq!(ipc(core.delete_content().await.unwrap_err()), content_maybe_deleted(), "{fault:?}");
        phone.clock.advance(3000);
        core.resume().await;
        a_moment().await;
        assert_eq!(core.pending_posts().await.unwrap()[0].state, UploadState::Failed, "{fault:?}");
        assert!(phone.server.seen("POST /posts").is_empty());
        assert_eq!(state(&core).await, SessionState::SignedIn);
    }
    // A clear answer, or a request that was never sent, says that nothing was deleted.
    let (phone, core) = Phone::signed_in().await;
    phone.server.fault("DELETE /me/content", Fault::Busy(9));
    assert_eq!(ipc(core.delete_content().await.unwrap_err()), (ErrorCode::RateLimited, String::new()));
    phone.server.cut().await;
    assert_eq!(ipc(core.delete_content().await.unwrap_err()), (ErrorCode::Offline, String::new()));
}

/// The person asked for the deletion, and the server's answer was lost.
async fn unanswered(accepted: bool) -> (Phone, MobileCore) {
    let (phone, core) = Phone::signed_in().await;
    phone.server.fault("POST /me/deletion", if accepted { Fault::After } else { Fault::Before(502) });
    assert_eq!(ipc(core.delete_account().await.unwrap_err()), maybe_deleted());
    (phone, core)
}

async fn a_moment() {
    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
}

#[tokio::test]
async fn a_repeat_that_never_left_says_nothing_about_the_first_request() {
    let (phone, core) = unanswered(true).await;
    phone.server.cut().await;
    core.resume().await;
    a_moment().await;
    assert_eq!((phone.has_task(), core.changes().borrow().notice), (true, None));
    // The same when the person tries again, or when the phone cannot save the task.
    assert_eq!(ipc(core.delete_account().await.unwrap_err()), maybe_deleted());
    let blocker = phone.dir.path().join("unfinished-task.part");
    std::fs::create_dir(&blocker).unwrap();
    core.resume().await;
    a_moment().await;
    assert_eq!((phone.has_task(), core.changes().borrow().notice), (true, None));
    std::fs::remove_dir(&blocker).unwrap();

    phone.server.connect().await;
    core.resume().await;
    eventually("erased", async || files_of(&phone, 1).is_empty() && !phone.has_task()).await;
    assert_eq!(state(&core).await, SessionState::SignedOut);
}

#[tokio::test]
async fn signing_out_first_settles_an_unanswered_deletion() {
    let (phone, core) = unanswered(true).await;
    core.sign_out().await.unwrap();
    assert_eq!((files_of(&phone, 1), phone.has_task()), (Vec::<PathBuf>::new(), false));
    assert_eq!((state(&core).await, phone.vault.text().as_str()), (SessionState::SignedOut, "{}"));

    // Refused: the records stay, and the person learns it.
    let (phone, core) = unanswered(false).await;
    phone.server.fault("POST /me/deletion", Fault::Problem(403, "UNAUTHENTICATED", "", ""));
    core.sign_out().await.unwrap();
    assert!(!files_of(&phone, 1).is_empty() && !phone.has_task());
    assert_eq!(state(&core).await, SessionState::SignedOut);
    assert_eq!(core.changes().borrow().notice, Some(Notice::DeletionRefused));
}

#[tokio::test]
async fn an_unanswered_deletion_is_settled_by_the_next_sign_in() {
    for signs_out in [true, false] {
        let (phone, core) = unanswered(true).await;
        if signs_out {
            phone.server.cut().await;
            core.sign_out().await.unwrap();
            phone.server.connect().await;
        } else {
            phone.server.with(|s| s.refresh.clear());
            phone.clock.advance(3600);
            assert!(core.my_profile().await.is_err());
            eventually("closed", async || core.account().is_none()).await;
        }
        assert!(!files_of(&phone, 1).is_empty());
        // Another person in between changes nothing.
        phone.google_gives(Ok(Some(2)));
        core.sign_in_google().await.unwrap();
        core.sign_out().await.unwrap();
        assert!(!files_of(&phone, 1).is_empty());

        phone.google_gives(Ok(Some(1)));
        assert_eq!(ipc(core.sign_in_google().await.unwrap_err()).1, "account/deleting");
        assert_eq!(files_of(&phone, 1), Vec::<PathBuf>::new(), "signs out: {signs_out}");
        assert!(!files_of(&phone, 2).is_empty());
    }
}

#[tokio::test]
async fn a_deletion_that_never_arrived_is_forgotten_at_the_next_sign_in() {
    let (phone, core) = unanswered(false).await;
    phone.server.cut().await;
    core.sign_out().await.unwrap();
    phone.server.connect().await;
    let before = requests(&phone);
    assert_eq!(core.sign_in_google().await.unwrap(), Some(SessionState::SignedIn));
    core.resume().await;
    a_moment().await;
    assert_eq!(requests(&phone), before);
    // Later the account is deleted on another phone. That does not reach the records here.
    phone.server.with(|s| s.deleting.insert(user(1)));
    assert!(core.my_profile().await.is_err());
    eventually("closed", async || core.account().is_none() && !phone.has_task()).await;
    assert!(!files_of(&phone, 1).is_empty());
}

#[tokio::test]
async fn a_notice_is_given_once_and_waits_for_the_interface() {
    let (phone, core) = unanswered(false).await;
    drop(core);
    let core = phone.start().await;
    eventually("refused", async || !phone.has_task()).await;
    eventually("said", async || core.changes().borrow().notice.is_some()).await;
    // An interface that opens only now still gets it.
    let changes = core.changes();
    assert_eq!(core.take_notice().map(AppEvent::from), Some(AppEvent::DeletionRefused));
    assert_eq!(core.take_notice(), None);
    assert!(!changes.has_changed().unwrap());
}
