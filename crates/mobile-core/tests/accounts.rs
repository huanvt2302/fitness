#![allow(clippy::unwrap_used, clippy::expect_used)]
mod common;

use std::{fs, path::Path, sync::atomic::Ordering::SeqCst};

use common::{NOW, Phone, eventually, fake::Fault, user};
use fitness_contracts::{ErrorCode, IpcError, ListActivitiesRequest, PublishRequest, SessionState};
use fitness_domain::{ActivityType, DataSource, NewActivity};
use fitness_mobile_core::{MobileCore, Storage, runs::RunCommand};
use uuid::Uuid;

fn activity() -> NewActivity {
    NewActivity {
        activity_type: ActivityType::Gym,
        source: DataSource::Manual,
        title: Some("Test".into()),
        started_at_ms: NOW - 60_000,
        ended_at_ms: NOW,
        utc_offset_minutes: 420,
        active_ms: 60_000,
        distance_m: None,
        avg_heart_rate_bpm: None,
        notes: None,
    }
}

async fn count(storage: &Storage) -> usize {
    let all =
        ListActivitiesRequest { from_date: "2020-01-01".into(), to_date: "2030-01-01".into(), cursor: None };
    storage.list_activities(&all).await.unwrap().items.len()
}

async fn records(core: &MobileCore) -> usize {
    count(&core.signed_in().await.unwrap().storage).await
}

/// The Phase 0 app: one database without an account.
async fn old_records(dir: &Path) {
    let old = Storage::open(dir, Uuid::nil()).await.unwrap();
    old.create_activity(activity(), NOW).await.unwrap();
    old.close().await;
}

fn db(dir: &Path, id: Uuid, suffix: &str) -> std::path::PathBuf {
    dir.join(format!("account-{id}.db{suffix}"))
}

async fn publish(phone: &Phone, core: &MobileCore, caption: &str) -> Uuid {
    let draft_id = phone.draft(core).await.draft_id;
    core.publish(PublishRequest {
        draft_id,
        caption: Some(caption.into()),
        visibility: None,
        group_id: None,
    })
    .await
    .unwrap();
    draft_id
}

#[tokio::test]
async fn old_records_go_to_the_first_account_only() {
    let phone = Phone::new().await;
    old_records(phone.dir.path()).await;
    let core = phone.start().await;
    // Nobody is signed in, so nothing is open.
    assert!(core.account().is_none());
    core.sign_in_google().await.unwrap();
    assert_eq!(records(&core).await, 1);
    core.sign_out().await.unwrap();

    phone.google_gives(Ok(Some(2)));
    core.sign_in_google().await.unwrap();
    assert_eq!(records(&core).await, 0);
    core.sign_out().await.unwrap();

    phone.google_gives(Ok(Some(1)));
    core.sign_in_google().await.unwrap();
    assert_eq!(records(&core).await, 1);
}

#[tokio::test]
async fn the_move_is_safe_at_every_stop() {
    for stop in 0..5 {
        let phone = Phone::new().await;
        let dir = phone.dir.path();
        old_records(dir).await;
        match stop {
            // The app was killed: the last records are only in the journal.
            0 => {
                let old = Storage::open(dir, Uuid::nil()).await.unwrap();
                old.create_activity(activity(), NOW).await.unwrap();
                for suffix in ["", "-wal", "-shm"] {
                    fs::copy(db(dir, Uuid::nil(), suffix), dir.join(format!("copy{suffix}"))).unwrap();
                }
                old.close().await;
                for suffix in ["", "-wal", "-shm"] {
                    fs::rename(dir.join(format!("copy{suffix}")), db(dir, Uuid::nil(), suffix)).unwrap();
                }
            }
            // Stopped after moving the journal files, of an emptied journal.
            1 => fs::write(db(dir, user(1), "-wal"), b"").unwrap(),
            // Useless journal files must not be mixed with the moved database.
            2 => {
                fs::write(db(dir, user(1), "-wal"), b"nonsense").unwrap();
                fs::write(db(dir, user(1), "-shm"), b"nonsense").unwrap();
            }
            // Stopped after moving everything, before the account was opened.
            3 => fs::rename(db(dir, Uuid::nil(), ""), db(dir, user(1), "")).unwrap(),
            _ => {}
        }
        let core = phone.start().await;
        core.sign_in_google().await.unwrap();
        assert_eq!(records(&core).await, if stop == 0 { 2 } else { 1 }, "stop {stop}");
        assert!(!db(dir, Uuid::nil(), "").exists());
    }
}

#[tokio::test]
async fn android_services_find_the_account_without_a_window() {
    let (phone, core) = Phone::signed_in().await;
    core.account().unwrap().storage.create_activity(activity(), NOW).await.unwrap();
    let run = core.account().unwrap().runs.start(420, None).await.unwrap();
    drop(core);
    phone.server.cut().await;
    let service = phone.open().await;
    let account = service.account().unwrap();
    assert_eq!(account.runs.current().await.unwrap().session_id, run.session_id);
    assert_eq!((account.id, count(&account.storage).await), (user(1), 1));
}

#[tokio::test]
async fn signing_out_deletes_everything_but_the_records() {
    for online in [true, false] {
        let (phone, core) = Phone::signed_in().await;
        core.account().unwrap().storage.create_activity(activity(), NOW).await.unwrap();
        core.feed(fitness_contracts::PageRequest::default()).await.unwrap();
        phone.server.fault("POST /media/uploads", Fault::Before(500));
        publish(&phone, &core, "words that must go").await;
        phone.draft(&core).await;
        eventually("first try", async || !phone.server.seen("POST /media/uploads").is_empty()).await;
        assert!(!phone.files_with("words that must go").is_empty());
        if !online {
            phone.server.cut().await;
        }
        core.sign_out().await.unwrap();

        assert_eq!(core.app_status("1").await.unwrap().session, SessionState::SignedOut);
        assert!(core.account().is_none() && core.signed_in().await.is_err());
        assert_eq!((phone.vault.text().as_str(), phone.active(), phone.has_task()), ("{}", None, false));
        for text in ["words that must go", "refresh-", "access-", "\"username\"", "JFIF"] {
            assert_eq!(phone.files_with(text), Vec::<std::path::PathBuf>::new(), "{text}, online: {online}");
        }
        assert_eq!(phone.server.with(|s| s.ended.len()), usize::from(online));
        assert_eq!(phone.google.forgotten.load(SeqCst), 1);
        assert_eq!(*phone.diary.0.lock().unwrap(), ["opened 1", "closed 1"]);
        // Again, for example after a double tap.
        core.sign_out().await.unwrap();
        let records = Storage::open(phone.dir.path(), user(1)).await.unwrap();
        assert_eq!(count(&records).await, 1);
    }
}

#[tokio::test]
async fn signing_out_is_refused_during_a_run() {
    let (phone, core) = Phone::signed_in().await;
    let account = core.account().unwrap();
    let run = account.runs.start(420, None).await.unwrap();
    let error = IpcError::from(core.sign_out().await.unwrap_err());
    assert_eq!((error.code, error.fields[0].field.as_str()), (ErrorCode::Conflict, "run"));
    assert_eq!(error.fields[0].reason, "unfinished");
    assert_eq!(core.app_status("1").await.unwrap().session, SessionState::SignedIn);
    assert!(!phone.has_task());
    account.runs.command(run.session_id, RunCommand::Discard).await.unwrap();
    core.sign_out().await.unwrap();
    // A command that still holds the old account cannot start a run in it.
    assert!(account.runs.start(420, None).await.is_err());
}

#[tokio::test]
async fn an_interrupted_sign_out_is_finished_at_the_next_start() {
    let (phone, core) = Phone::signed_in().await;
    phone.server.fault("POST /media/uploads", Fault::Before(500));
    publish(&phone, &core, "words that must go").await;
    eventually("first try", async || !phone.server.seen("POST /media/uploads").is_empty()).await;
    drop(core);
    let task = serde_json::json!({ "account": user(1), "step": "SIGN_OUT" });
    fs::write(phone.dir.path().join("unfinished-task"), task.to_string()).unwrap();
    // Android's service comes first and must not open the account.
    assert!(phone.open().await.account().is_none());
    let core = phone.start().await;
    assert_eq!(core.app_status("1").await.unwrap().session, SessionState::SignedOut);
    assert_eq!((phone.vault.text().as_str(), phone.has_task()), ("{}", false));
    assert!(phone.files_with("words that must go").is_empty());
}

#[tokio::test]
async fn a_stop_during_sign_in_leaves_the_person_signed_out() {
    // The account was opened, but the session was not saved.
    let (phone, core) = Phone::signed_in().await;
    drop(core);
    phone.vault.values.lock().unwrap().clear();
    let core = phone.start().await;
    assert_eq!(core.app_status("1").await.unwrap().session, SessionState::SignedOut);
    assert_eq!(phone.active(), None);

    // A session of another account than the open one is not used.
    let (phone, core) = Phone::signed_in().await;
    drop(core);
    fs::write(phone.dir.path().join("active-account"), user(2).to_string()).unwrap();
    let core = phone.start().await;
    assert_eq!(core.app_status("1").await.unwrap().session, SessionState::SignedOut);
    assert_eq!(phone.vault.text(), "{}");
}

#[tokio::test]
async fn a_session_that_cannot_be_saved_does_not_start() {
    let phone = Phone::new().await;
    let core = phone.start().await;
    phone.vault.broken.store(true, SeqCst);
    assert_eq!(IpcError::from(core.sign_in_google().await.unwrap_err()).code, ErrorCode::Storage);
    assert_eq!(phone.active(), None);
    phone.vault.broken.store(false, SeqCst);
    assert_eq!(core.sign_in_google().await.unwrap(), Some(SessionState::NeedsProfile));
}

#[tokio::test]
async fn another_person_never_sends_the_posts_of_the_first() {
    let (phone, core) = Phone::signed_in().await;
    phone.server.add_profile(user(2), "binh");
    phone.server.fault("POST /media/uploads", Fault::Before(500));
    publish(&phone, &core, "words of the first").await;
    eventually("first try", async || !phone.server.seen("POST /media/uploads").is_empty()).await;
    // The session ends by itself, so the post stays on the phone.
    phone.clock.advance(3600);
    phone.server.with(|s| s.refresh.clear());
    assert!(core.my_profile().await.is_err());
    eventually("closed", async || core.account().is_none()).await;
    assert!(!phone.files_with("words of the first").is_empty());

    phone.google_gives(Ok(Some(2)));
    core.sign_in_google().await.unwrap();
    assert!(phone.files_with("words of the first").is_empty());
    assert!(core.pending_posts().await.unwrap().is_empty());
    core.resume().await;
    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    assert_eq!(phone.server.with(|s| s.posts.len()), 0);
}

#[tokio::test]
async fn two_quick_taps_sign_in_once() {
    let phone = Phone::new().await;
    phone.server.add_profile(user(1), "an");
    let core = phone.start().await;
    let (first, second) = tokio::join!(core.sign_in_google(), core.sign_in_google());
    assert_eq!(
        (first.unwrap(), second.unwrap()),
        (Some(SessionState::SignedIn), Some(SessionState::SignedIn))
    );
    assert_eq!(*phone.diary.0.lock().unwrap(), ["opened 1"]);
    assert_eq!(phone.server.with(|s| s.ended.len()), 1);
}

fn damage(dir: &Path, id: Uuid) -> Vec<u8> {
    for suffix in ["-wal", "-shm"] {
        let _ = fs::remove_file(db(dir, id, suffix));
    }
    let good = fs::read(db(dir, id, "")).unwrap();
    fs::write(db(dir, id, ""), vec![9; 40_960]).unwrap();
    good
}

#[tokio::test]
async fn the_app_starts_when_the_records_cannot_be_opened() {
    let (phone, core) = Phone::signed_in().await;
    let account = core.account().unwrap();
    account.storage.create_activity(activity(), NOW).await.unwrap();
    account.storage.close().await;
    drop((core, account));
    let dir = phone.dir.path();
    let good = damage(dir, user(1));

    let core = phone.start().await;
    assert!(core.account().is_none());
    for _ in 0..2 {
        assert_eq!(IpcError::from(core.app_status("1").await.unwrap_err()).code, ErrorCode::Storage);
        assert_eq!(IpcError::from(core.sign_in_google().await.unwrap_err()).code, ErrorCode::Storage);
    }
    // Nothing was deleted: neither the file nor the session.
    assert_eq!(fs::read(db(dir, user(1), "")).unwrap(), vec![9; 40_960]);
    assert!(phone.vault.text().contains("refresh-"));
    // The reason is gone, for example because the phone has room again.
    fs::write(db(dir, user(1), ""), good).unwrap();
    assert_eq!(core.app_status("1").await.unwrap().session, SessionState::SignedIn);
    assert_eq!(records(&core).await, 1);

    // Signing out works too, and is remembered.
    core.account().unwrap().storage.close().await;
    drop(core);
    damage(dir, user(1));
    let core = phone.start().await;
    core.sign_out().await.unwrap();
    assert_eq!(phone.start().await.app_status("1").await.unwrap().session, SessionState::SignedOut);
    assert!(db(dir, user(1), "").exists());
}

#[tokio::test]
async fn damaged_records_of_one_person_do_not_keep_others_out() {
    let (phone, core) = Phone::signed_in().await;
    let dir = phone.dir.path();
    phone.server.fault("POST /media/uploads", Fault::Before(500));
    publish(&phone, &core, "unsent").await;
    eventually("first try", async || !phone.server.seen("POST /media/uploads").is_empty()).await;
    phone.clock.advance(3600);
    phone.server.with(|s| s.refresh.clear());
    assert!(core.my_profile().await.is_err());
    // SQLite removes the journal when the last connection closes.
    eventually("closed", async || !db(dir, user(1), "-wal").exists()).await;
    let good = damage(dir, user(1));

    phone.google_gives(Ok(Some(2)));
    core.sign_in_google().await.unwrap();
    assert_eq!(core.account().unwrap().id, user(2));
    assert!(phone.files_with("JFIF").is_empty());
    assert_eq!(fs::read(db(dir, user(1), "")).unwrap(), vec![9; 40_960]);
    core.sign_out().await.unwrap();
    // As soon as the file can be opened again, the unsent post goes from there too.
    fs::write(db(dir, user(1), ""), good).unwrap();
    core.sign_in_google().await.unwrap();
    assert!(phone.files_with("unsent").is_empty());

    // An interrupted sign-out of damaged records can finish.
    core.sign_out().await.unwrap();
    damage(dir, user(1));
    let task = serde_json::json!({ "account": user(1), "step": "SIGN_OUT" });
    fs::write(dir.join("unfinished-task"), task.to_string()).unwrap();
    let core = phone.start().await;
    assert_eq!(core.app_status("1").await.unwrap().session, SessionState::SignedOut);
    assert!(!phone.has_task());
}

#[tokio::test]
async fn a_command_that_outlives_its_account_is_told_that_nobody_is_signed_in() {
    let (_phone, core) = Phone::signed_in().await;
    let account = core.account().unwrap();
    core.sign_out().await.unwrap();
    let error = account.storage.schema_version().await.unwrap_err();
    assert_eq!(IpcError::from(error).code, ErrorCode::Unauthenticated);
}
