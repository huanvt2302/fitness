#![allow(clippy::unwrap_used, clippy::expect_used)]
mod common;

use common::{
    JPEG, Phone,
    fake::{Fault, post},
    user,
};
use fitness_contracts::{ErrorCode, IpcError, PageRequest, PostRequest, UserRequest, UserToggleRequest};
use fitness_mobile_core::MobileCore;

const POST: &str = "00000000-0000-0000-0000-0000000000aa";
const MEDIA: &str = "00000000-0000-0000-0000-0000000000bb";

async fn with_post() -> (Phone, MobileCore, String) {
    let (phone, core) = Phone::signed_in().await;
    phone.server.with(|s| s.posts.push(post(POST, user(2), MEDIA, "hello")));
    (phone, core, format!("/post/{POST}/{MEDIA}"))
}

fn downloads(phone: &Phone) -> usize {
    phone.server.seen("GET /files/media").len()
}

async fn code(core: &MobileCore, path: &str) -> ErrorCode {
    IpcError::from(core.picture(path).await.unwrap_err()).code
}

#[tokio::test]
async fn the_api_is_asked_at_every_view() {
    let (phone, core, path) = with_post().await;
    for _ in 0..3 {
        assert_eq!(core.picture(&path).await.unwrap(), JPEG);
    }
    assert_eq!(phone.server.seen(&format!("GET /posts/{POST}/media")).len(), 3);
    assert_eq!(downloads(&phone), 1);
    assert_eq!(phone.server.seen("GET /files/media")[0].token, None);
}

#[tokio::test]
async fn a_refusal_deletes_the_copy_and_a_failure_does_not_show_it() {
    let (phone, core, path) = with_post().await;
    core.picture(&path).await.unwrap();
    for (fault, expected) in
        [(Fault::Before(500), ErrorCode::Internal), (Fault::Busy(1), ErrorCode::RateLimited)]
    {
        phone.server.fault("GET /posts", fault);
        assert_eq!(code(&core, &path).await, expected);
    }
    // Offline, the copy is shown.
    phone.server.cut().await;
    assert_eq!(core.picture(&path).await.unwrap(), JPEG);
    phone.server.connect().await;
    // The friendship ends. The copy must not come back when the phone is offline again.
    phone.server.with(|s| s.posts.clear());
    assert_eq!(code(&core, &path).await, ErrorCode::NotFound);
    phone.server.cut().await;
    assert_eq!(code(&core, &path).await, ErrorCode::Offline);
}

#[tokio::test]
async fn only_plain_pictures_are_passed_on() {
    let (phone, core, path) = with_post().await;
    phone.server.with(|s| s.files.insert(format!("/files/media/{MEDIA}"), b"<script>".to_vec()));
    assert_eq!(code(&core, &path).await, ErrorCode::Internal);
    for bad in ["/", "/draft/../../active-account", "/post/x/y", "/other"] {
        assert_eq!(code(&core, bad).await, ErrorCode::NotFound, "{bad}");
    }
    core.sign_out().await.unwrap();
    assert_eq!(code(&core, &path).await, ErrorCode::Unauthenticated);
}

#[tokio::test]
async fn a_draft_of_another_account_is_not_found() {
    let (phone, core) = Phone::signed_in().await;
    let draft = phone.draft(&core).await.draft_id;
    let path = format!("/draft/{draft}");
    assert_eq!(core.picture(&path).await.unwrap(), JPEG);
    core.sign_out().await.unwrap();
    phone.google_gives(Ok(Some(2)));
    core.sign_in_google().await.unwrap();
    assert_eq!(code(&core, &path).await, ErrorCode::NotFound);
}

#[tokio::test]
async fn blocking_and_deleting_remove_copies_from_the_phone() {
    let (phone, core, path) = with_post().await;
    let avatar = format!("/avatar/{}/{MEDIA}", user(2));
    phone.server.reply(
        &format!("GET /users/{}/avatar", user(2)),
        200,
        serde_json::json!({ "url": format!("{}/files/media/{MEDIA}", phone.server.url), "expiresInSeconds": 60 }),
    );
    core.feed(PageRequest::default()).await.unwrap();
    core.picture(&path).await.unwrap();
    core.picture(&avatar).await.unwrap();
    let blocked = serde_json::json!({ "kind": "BLOCKED", "isCloseFriend": false });
    phone.server.reply(&format!("PUT /blocks/{}", user(2)), 200, blocked);
    core.set_blocked(UserToggleRequest { user_id: user(2), on: true }).await.unwrap();
    phone.server.cut().await;
    assert_eq!(code(&core, &path).await, ErrorCode::Offline);
    assert_eq!(code(&core, &avatar).await, ErrorCode::Offline);
    assert!(core.feed(PageRequest::default()).await.unwrap().items.is_empty());

    phone.server.connect().await;
    core.picture(&path).await.unwrap();
    core.delete_post(PostRequest { post_id: POST.parse().unwrap() }).await.unwrap();
    phone.server.cut().await;
    assert_eq!(code(&core, &path).await, ErrorCode::Offline);
}

#[tokio::test]
async fn blocking_also_removes_pictures_of_older_posts() {
    let (phone, core, path) = with_post().await;
    core.picture(&path).await.unwrap();
    // The post is not on the first page any more.
    phone.server.with(|s| s.posts.clear());
    core.feed(PageRequest::default()).await.unwrap();
    phone.server.reply(
        &format!("DELETE /friends/{}", user(2)),
        200,
        serde_json::json!({ "kind": "NONE", "isCloseFriend": false }),
    );
    core.remove_friend(UserRequest { user_id: user(2) }).await.unwrap();
    phone.server.cut().await;
    assert_eq!(code(&core, &path).await, ErrorCode::Offline);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn a_picture_that_is_saved_twice_at_once_is_never_empty() {
    let (phone, core) = Phone::signed_in().await;
    let end = JPEG.len() - 2;
    let big = [&JPEG[..end], &vec![7; 100_000], &JPEG[end..]].concat();
    let link = serde_json::json!({ "url": format!("{}/files/a", phone.server.url), "expiresInSeconds": 60 });
    phone.server.with(|s| s.files.insert("/files/a".into(), big.clone()));
    phone.server.reply(&format!("GET /users/{}/avatar", user(5)), 200, link);
    for version in 0..60 {
        let path = format!("/avatar/{}/{}", user(5), user(version));
        let views: Vec<_> = (0..12)
            .map(|i| {
                let (core, path) = (core.clone(), path.clone());
                tokio::spawn(async move {
                    tokio::time::sleep(std::time::Duration::from_micros(i * 700)).await;
                    core.picture(&path).await.unwrap().len()
                })
            })
            .collect();
        for view in views {
            assert_eq!(view.await.unwrap(), big.len());
        }
    }
}
