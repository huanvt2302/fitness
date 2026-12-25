//! What others shared stays readable without the server for 7 days at most (C16).
#![allow(clippy::unwrap_used, clippy::expect_used)]
mod common;

use common::{
    JPEG, Phone, all_files, eventually,
    fake::{Fault, post},
    user,
};
use fitness_contracts::{ErrorCode, Feed, IpcError, PageRequest, UserPageRequest};
use fitness_mobile_core::{CoreError, MobileCore};
use serde_json::json;

const HOUR: u64 = 60 * 60;
const DAY: u64 = 24 * HOUR;
const FRIEND: &str = "words of a friend";
const MINE: &str = "words of my own";

/// Posts 20 and 10 are the friend's and one's own. Their pictures are 21 and 11.
fn picture(post: u128) -> String {
    format!("/post/{}/{}", user(post), user(post + 1))
}

fn avatar(of: u128) -> String {
    format!("/avatar/{}/{}", user(of), user(5))
}

async fn feed(core: &MobileCore) -> Result<Feed, CoreError> {
    core.feed(PageRequest::default()).await
}

async fn captions(core: &MobileCore) -> Vec<String> {
    feed(core).await.unwrap().items.into_iter().filter_map(|post| post.caption).collect()
}

async fn is_offline(core: &MobileCore, path: &str) -> bool {
    core.picture(path).await.is_err_and(|e| IpcError::from(e).code == ErrorCode::Offline)
}

fn saved(phone: &Phone) -> usize {
    all_files(phone.dir.path()).iter().filter(|p| p.to_string_lossy().contains("pictures")).count()
}

/// The feed, two post pictures and two profile pictures were seen, and then the connection is lost.
async fn seen_everything() -> (Phone, MobileCore) {
    let (phone, core) = Phone::signed_in().await;
    phone.server.with(|s| {
        s.posts.push(post(&user(20).to_string(), user(2), &user(21).to_string(), FRIEND));
        s.posts.push(post(&user(10).to_string(), user(1), &user(11).to_string(), MINE));
        s.files.insert("/files/avatar".into(), JPEG.to_vec());
    });
    for person in [1, 2] {
        let link = json!({ "url": format!("{}/files/avatar", phone.server.url), "expiresInSeconds": 60 });
        phone.server.reply(&format!("GET /users/{}/avatar", user(person)), 200, link);
    }
    look(&core).await;
    phone.server.cut().await;
    (phone, core)
}

async fn look(core: &MobileCore) {
    feed(core).await.unwrap();
    for path in [picture(20), picture(10), avatar(1), avatar(2)] {
        assert_eq!(core.picture(&path).await.unwrap(), JPEG);
    }
}

/// Only one's own content is left, on the screen and in the files.
async fn only_own_is_left(phone: &Phone, core: &MobileCore) {
    assert_eq!(captions(core).await, [MINE]);
    assert!(is_offline(core, &picture(20)).await && is_offline(core, &avatar(2)).await);
    assert_eq!(core.picture(&picture(10)).await.unwrap(), JPEG);
    assert_eq!(core.picture(&avatar(1)).await.unwrap(), JPEG);
    assert_eq!((saved(phone), phone.files_with(FRIEND).len()), (2, 0));
}

#[tokio::test]
async fn copies_of_others_end_after_seven_days_and_own_ones_do_not() {
    let (phone, core) = seen_everything().await;
    phone.clock.advance(7 * DAY - 60);
    assert_eq!(captions(&core).await, [FRIEND, MINE]);
    for path in [picture(20), picture(10), avatar(1), avatar(2)] {
        assert_eq!(core.picture(&path).await.unwrap(), JPEG);
    }
    // Looking at a copy is no confirmation.
    phone.clock.advance(60);
    only_own_is_left(&phone, &core).await;
    phone.clock.advance(400 * DAY);
    only_own_is_left(&phone, &core).await;
    // With a connection everything is there again.
    phone.server.connect().await;
    look(&core).await;
    assert_eq!(captions(&core).await, [FRIEND, MINE]);
}

#[tokio::test]
async fn a_page_with_only_posts_of_others_is_gone_as_a_whole() {
    let (phone, core) = Phone::signed_in().await;
    phone.server.with(|s| s.posts.push(post(&user(20).to_string(), user(2), &user(21).to_string(), FRIEND)));
    feed(&core).await.unwrap();
    phone.server.cut().await;
    phone.clock.advance(7 * DAY);
    // Not an empty page, which would say that there are no posts.
    assert_eq!(IpcError::from(feed(&core).await.unwrap_err()).code, ErrorCode::Offline);
    assert!(phone.files_with(FRIEND).is_empty());
}

#[tokio::test]
async fn only_an_answer_of_the_server_starts_the_time_again() {
    let (phone, core) = seen_everything().await;
    phone.clock.advance(5 * DAY);
    phone.server.connect().await;
    // One picture is confirmed. The server fails for the other and for the feed.
    core.picture(&picture(20)).await.unwrap();
    phone.server.fault("GET /users", Fault::Before(500));
    phone.server.fault("GET /feed", Fault::Before(500));
    assert!(core.picture(&avatar(2)).await.is_err() && feed(&core).await.is_err());
    phone.server.cut().await;
    phone.clock.advance(2 * DAY);
    assert_eq!(core.picture(&picture(20)).await.unwrap(), JPEG);
    assert!(is_offline(&core, &avatar(2)).await);
    assert_eq!(captions(&core).await, [MINE]);
    phone.clock.advance(5 * DAY);
    only_own_is_left(&phone, &core).await;
}

#[tokio::test]
async fn a_clock_that_is_set_back_does_not_keep_copies() {
    // The time in between is unknown, so nothing of others stays.
    let (phone, core) = seen_everything().await;
    phone.clock.advance(6 * DAY);
    assert_eq!(captions(&core).await, [FRIEND, MINE]);
    phone.clock.set_back(6 * DAY);
    only_own_is_left(&phone, &core).await;

    // Small steps, as when the phone corrects its clock, delete nothing. They do not stop the time either:
    // here the clock never moves forward.
    let (phone, core) = seen_everything().await;
    for hour in 0..7 * 24 {
        assert_eq!(captions(&core).await.len(), 2, "{hour}");
        phone.clock.advance(HOUR);
        phone.clock.set_back(HOUR + 4 * 60);
    }
    only_own_is_left(&phone, &core).await;
}

#[tokio::test]
async fn a_restart_of_the_phone_does_not_stop_the_time() {
    // Switched off for a week.
    let (phone, core) = seen_everything().await;
    drop(core);
    phone.clock.advance(7 * DAY);
    phone.clock.reboot();
    only_own_is_left(&phone, &phone.start().await).await;

    // Restarted with an earlier time.
    let (phone, core) = seen_everything().await;
    drop(core);
    phone.clock.set_back(DAY);
    phone.clock.reboot();
    only_own_is_left(&phone, &phone.start().await).await;

    // A plain restart after a day changes nothing.
    let (phone, core) = seen_everything().await;
    drop(core);
    phone.clock.advance(DAY);
    phone.clock.reboot();
    let core = phone.start().await;
    assert_eq!((captions(&core).await.len(), saved(&phone)), (2, 4));
    phone.clock.advance(6 * DAY);
    only_own_is_left(&phone, &core).await;
}

#[tokio::test]
async fn expired_copies_are_deleted_without_being_looked_at() {
    // While the app runs.
    let (phone, core) = seen_everything().await;
    phone.clock.advance(7 * DAY);
    core.resume().await;
    eventually("deleted", async || saved(&phone) == 2 && phone.files_with(FRIEND).is_empty()).await;

    // When only an Android service opens the records.
    let (phone, core) = seen_everything().await;
    drop(core);
    phone.clock.advance(7 * DAY);
    let _core = phone.open().await;
    assert_eq!((saved(&phone), phone.files_with(FRIEND).len()), (2, 0));
}

#[tokio::test]
async fn copies_without_a_known_confirmation_are_deleted() {
    let (phone, core) = seen_everything().await;
    let writer = core.account().unwrap().storage.writer().clone();
    // As left by the version of the app before this rule.
    sqlx::query("UPDATE social_cache SET confirmed_age_ms = NULL").execute(&writer).await.unwrap();
    sqlx::query("DELETE FROM saved_pictures").execute(&writer).await.unwrap();
    assert_eq!(captions(&core).await, [MINE]);
    assert_eq!((saved(&phone), phone.files_with(FRIEND).len()), (0, 0));
}

#[tokio::test]
async fn a_picture_of_an_older_own_post_is_exempt_too() {
    let (phone, core) = Phone::signed_in().await;
    // It is on the page of one's own posts, and not on the first page of the feed.
    let mine = post(&user(10).to_string(), user(1), &user(11).to_string(), MINE);
    phone.server.with(|s| s.posts.push(mine.clone()));
    let page = json!({ "items": [mine], "nextCursor": null });
    phone.server.reply(&format!("GET /users/{}/posts", user(1)), 200, page);
    core.posts_of(UserPageRequest { user_id: user(1), cursor: None }).await.unwrap();
    core.picture(&picture(10)).await.unwrap();
    drop(core);
    // Confirmed again after a restart, before any page has said whose post it is.
    let core = phone.start().await;
    core.picture(&picture(10)).await.unwrap();
    phone.server.cut().await;
    phone.clock.advance(30 * DAY);
    assert_eq!(core.picture(&picture(10)).await.unwrap(), JPEG);
}

#[tokio::test]
async fn nothing_is_shown_when_the_age_cannot_be_checked() {
    let (_phone, core) = seen_everything().await;
    let writer = core.account().unwrap().storage.writer().clone();
    sqlx::query("DROP TABLE copy_clock").execute(&writer).await.unwrap();
    assert_eq!(IpcError::from(feed(&core).await.unwrap_err()).code, ErrorCode::Storage);
    assert_eq!(IpcError::from(core.picture(&picture(20)).await.unwrap_err()).code, ErrorCode::Storage);
}
