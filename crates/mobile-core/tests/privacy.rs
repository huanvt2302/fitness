//! Rule C18: a narrower choice always wins, and a late wider one never takes effect unnoticed.
#![allow(clippy::unwrap_used, clippy::expect_used)]
mod common;

use std::time::Duration;

use PostVisibility::{CloseFriends, Friends, OnlyMe};
use common::{
    Phone,
    fake::{Fault, post},
    user,
};
use fitness_contracts::*;
use fitness_mobile_core::{CoreError, MobileCore};
use serde_json::{Value, json};
use uuid::Uuid;

const POST: Uuid = Uuid::from_u128(0xaa);
const WORDS: &str = "wordsRevision/outdated";
const PRIVACY: &str = "privacyRevision/outdated";

fn ipc(error: CoreError) -> (ErrorCode, String) {
    let error = IpcError::from(error);
    let fields: Vec<_> = error.fields.iter().map(|f| format!("{}/{}", f.field, f.reason)).collect();
    (error.code, fields.join(" "))
}

fn default(revision: i32, to: PostVisibility) -> UpdateProfileRequest {
    UpdateProfileRequest {
        privacy_revision: Some(revision),
        default_visibility: Some(to),
        ..Default::default()
    }
}

fn audience(revision: i32, to: PostVisibility) -> UpdatePostRequest {
    UpdatePostRequest { privacy_revision: Some(revision), visibility: Some(to), ..caption(None, None) }
}

fn caption(words_revision: Option<i32>, text: Option<&str>) -> UpdatePostRequest {
    let caption = text.map(Into::into);
    UpdatePostRequest { post_id: POST, words_revision, caption, privacy_revision: None, visibility: None }
}

async fn with_post(visibility: &str) -> (Phone, MobileCore) {
    let (phone, core) = Phone::signed_in().await;
    let mut own = post(&POST.to_string(), user(1), &user(3).to_string(), "old");
    own["visibility"] = visibility.into();
    own["wordsRevision"] = 1.into();
    own["privacyRevision"] = 1.into();
    phone.server.with(|s| s.posts.push(own));
    (phone, core)
}

async fn read(core: &MobileCore) -> Post {
    core.post(PostRequest { post_id: POST }).await.unwrap()
}

fn stored(phone: &Phone, field: &str) -> Value {
    phone.server.with(|s| s.posts[0][field].clone())
}

fn stored_me(phone: &Phone, field: &str) -> Value {
    phone.server.with(|s| s.profiles[&user(1)][field].clone())
}

/// The profile as the page sees it: the default, and whether it is known.
async fn seen_me(core: &MobileCore) -> (PostVisibility, bool) {
    let own = core.my_profile().await.unwrap();
    (own.profile.default_visibility, own.privacy_known)
}

#[tokio::test]
async fn a_change_whose_answer_was_lost_is_a_success_when_everything_is_as_asked() {
    let (phone, core) = with_post("ONLY_ME").await;
    phone.server.fault("PATCH /me", Fault::After);
    let all = UpdateProfileRequest {
        words_revision: Some(1),
        display_name: Some(" New ".into()),
        bio: Some(" ".into()),
        preferred_activities: Some(vec![ActivityKind::Gym]),
        searchable: Some(false),
        ..default(1, Friends)
    };
    let done = core.update_profile(all.clone()).await.unwrap();
    assert_eq!((done.default_visibility, done.privacy_revision, done.words_revision), (Friends, 2, 2));
    phone.server.fault("PATCH /posts", Fault::After);
    let done = core.update_post(audience(1, Friends)).await.unwrap();
    assert_eq!((done.visibility, done.privacy_revision), (Some(Friends), Some(2)));
    phone.server.fault("PATCH /posts", Fault::After);
    let done = core.update_post(caption(Some(1), Some(" new "))).await.unwrap();
    assert_eq!((done.caption.as_deref(), done.words_revision), (Some("new"), Some(2)));
    // Nothing had to be sent twice.
    assert_eq!((phone.server.seen("PATCH /me").len(), phone.server.seen("PATCH /posts").len()), (1, 2));

    // Each single value counts.
    for (field, other, part) in [
        ("displayName", json!("Other"), WORDS),
        ("bio", json!("other"), WORDS),
        ("preferredActivities", json!([]), WORDS),
        ("defaultVisibility", json!("ONLY_ME"), "wordsRevision/outdated privacyRevision/outdated"),
    ] {
        let set = |value| {
            phone.server.with(|s| std::mem::replace(&mut s.profiles.get_mut(&user(1)).unwrap()[field], value))
        };
        let old = set(other);
        assert_eq!(ipc(core.update_profile(all.clone()).await.unwrap_err()).1, part, "{field}");
        set(old);
    }
    // The switch alone is not as asked. It is the narrower value, so it is set, and then everything is.
    phone.server.with(|s| s.profiles.get_mut(&user(1)).unwrap()["searchable"] = true.into());
    assert!(!core.update_profile(all).await.unwrap().searchable);
}

/// Attacks P2 and S3: the connection breaks, the app shows the old audience, and then the request arrives.
#[tokio::test]
async fn a_lost_wider_choice_that_arrives_late_does_nothing() {
    let (phone, core) = with_post("ONLY_ME").await;
    for status in [502, 500] {
        let revision = read(&core).await.privacy_revision.unwrap();
        phone.server.fault("PATCH /posts", Fault::Before(status));
        assert!(core.update_post(audience(revision, Friends)).await.is_err());
        let sent = phone.server.seen("PATCH /posts");
        let [.., lost, again] = sent.as_slice() else { panic!("{sent:?}") };
        // What the server had is sent again, in a form that can never widen anything.
        let same = json!({ "wordsRevision": null, "caption": null, "privacyRevision": null, "visibility": "ONLY_ME" });
        assert_eq!(again.body, same);
        assert_eq!(read(&core).await.visibility, Some(OnlyMe));
        assert_eq!(phone.server.arrive(lost), 409);
    }
    assert_eq!(stored(&phone, "visibility"), "ONLY_ME");

    phone.server.fault("PATCH /me", Fault::Before(502));
    let on = UpdateProfileRequest { searchable: Some(true), ..default(1, Friends) };
    assert_eq!(ipc(core.update_profile(on).await.unwrap_err()).0, ErrorCode::Offline);
    assert_eq!(seen_me(&core).await, (OnlyMe, true));
    assert_eq!(phone.server.arrive(&phone.server.seen("PATCH /me")[0]), 409);
    assert_eq!(stored_me(&phone, "defaultVisibility"), "ONLY_ME");
    // The person can choose again. The late request also asked for the search value that was stored, so it counted.
    assert_eq!(core.update_profile(default(3, Friends)).await.unwrap().default_visibility, Friends);
}

#[tokio::test]
async fn while_it_cannot_be_settled_the_audience_is_not_known_also_after_a_restart() {
    let (phone, core) = with_post("ONLY_ME").await;
    core.feed(PageRequest::default()).await.unwrap();
    core.my_profile().await.unwrap();
    for path in ["/me", "/posts"] {
        // The choice is lost, and then everything that would settle it.
        phone.server.fault(&format!("PATCH {path}"), Fault::Before(502));
        phone.server.fault(&format!("GET {path}"), Fault::Before(502));
    }
    core.update_profile(default(1, Friends)).await.unwrap_err();
    core.update_post(audience(1, Friends)).await.unwrap_err();
    let lost = [phone.server.seen("PATCH /me")[0].clone(), phone.server.seen("PATCH /posts")[0].clone()];

    drop(core);
    let core = phone.start().await;
    phone.server.cut().await;
    assert_eq!(seen_me(&core).await, (OnlyMe, false));
    let feed = core.feed(PageRequest::default()).await.unwrap();
    assert_eq!((feed.items[0].visibility, feed.saved_at_ms.is_some()), (None, true));

    // The state can be read, but not settled.
    phone.server.connect().await;
    phone.server.fault("PATCH /me", Fault::Before(502));
    phone.server.fault("PATCH /posts", Fault::Before(502));
    assert_eq!(seen_me(&core).await, (OnlyMe, false));
    assert_eq!(core.feed(PageRequest::default()).await.unwrap().items[0].visibility, None);

    // One of the choices arrives before the next look, the other one after it. Both end as shown.
    assert_eq!(phone.server.arrive(&lost[0]), 200);
    assert_eq!(seen_me(&core).await, (Friends, true));
    let feed = core.feed(PageRequest::default()).await.unwrap();
    assert_eq!(feed.items[0].visibility, Some(OnlyMe));
    assert_eq!(phone.server.arrive(&lost[1]), 409);
    // From here on, reading sends nothing.
    let sent = phone.server.seen("PATCH").len();
    seen_me(&core).await;
    core.feed(PageRequest::default()).await.unwrap();
    let mine = core.posts_of(UserPageRequest { user_id: user(1), cursor: None }).await.unwrap();
    assert_eq!(mine.items[0].visibility, Some(OnlyMe));
    assert_eq!(phone.server.seen("PATCH").len(), sent);
}

#[tokio::test]
async fn a_refused_choice_or_one_that_never_left_changes_nothing() {
    let (phone, core) = with_post("ONLY_ME").await;
    core.feed(PageRequest::default()).await.unwrap();
    core.my_profile().await.unwrap();
    phone.server.fault("PATCH /me", Fault::Busy(3));
    assert_eq!(ipc(core.update_profile(default(1, Friends)).await.unwrap_err()).0, ErrorCode::RateLimited);
    phone.server.cut().await;
    assert_eq!(ipc(core.update_profile(default(1, Friends)).await.unwrap_err()).0, ErrorCode::Offline);
    core.update_post(audience(1, Friends)).await.unwrap_err();
    assert_eq!(seen_me(&core).await, (OnlyMe, true));
    assert_eq!(core.feed(PageRequest::default()).await.unwrap().items[0].visibility, Some(OnlyMe));
    phone.server.connect().await;
    assert_eq!(seen_me(&core).await, (OnlyMe, true));
    assert_eq!(
        (stored_me(&phone, "privacyRevision"), stored(&phone, "privacyRevision")),
        (json!(1), json!(1))
    );
}

/// Attacks P9 and F3: the words are saved while the narrowing is slow.
#[tokio::test]
async fn new_words_do_not_cancel_a_slow_narrowing() {
    let (phone, core) = with_post("FRIENDS").await;
    phone.server.with(|s| s.profiles.get_mut(&user(1)).unwrap()["defaultVisibility"] = "FRIENDS".into());
    phone.server.fault("PATCH /posts", Fault::Slow(300));
    phone.server.fault("PATCH /me", Fault::Slow(300));
    let words = async {
        while phone.server.seen("PATCH").len() < 2 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        // Meanwhile nobody knows the audience, for example a page that was opened again.
        assert_eq!(seen_me(&core).await, (Friends, false));
        assert_eq!(read(&core).await.visibility, None);
        let named = UpdateProfileRequest {
            words_revision: Some(1),
            display_name: Some("New".into()),
            ..Default::default()
        };
        assert_eq!(core.update_profile(named).await.unwrap().display_name, "New");
        let fixed = core.update_post(caption(Some(1), Some("fixed"))).await.unwrap();
        assert_eq!((fixed.caption.as_deref(), fixed.visibility), (Some("fixed"), None));
        assert_eq!(stored(&phone, "visibility"), "FRIENDS");
    };
    let (me, post, ()) =
        tokio::join!(core.update_profile(default(1, OnlyMe)), core.update_post(audience(1, OnlyMe)), words);
    let (me, post) = (me.unwrap(), post.unwrap());
    assert_eq!((me.default_visibility, me.display_name.as_str()), (OnlyMe, "New"));
    assert_eq!((post.visibility, post.caption.as_deref()), (Some(OnlyMe), Some("fixed")));
    assert_eq!((seen_me(&core).await, read(&core).await.visibility), ((OnlyMe, true), Some(OnlyMe)));
}

/// Attacks P10 and S2: the screen was opened again while the first choice was slow, so both name one revision.
#[tokio::test]
async fn the_narrower_of_two_choices_wins_in_every_order() {
    for (first, second) in [(Friends, OnlyMe), (OnlyMe, Friends), (Friends, CloseFriends)] {
        let (phone, core) = with_post("FRIENDS").await;
        let start = if first == OnlyMe { "FRIENDS" } else { "ONLY_ME" };
        phone.server.with(|s| s.posts[0]["visibility"] = start.into());
        phone.server.fault("PATCH /posts", Fault::Slow(100));
        let later = async {
            tokio::time::sleep(Duration::from_millis(30)).await;
            core.update_post(audience(1, second)).await
        };
        let (_, now) = tokio::join!(core.update_post(audience(1, first)), later);
        assert!(now.is_ok(), "{first:?} {second:?}");
        assert_eq!(read(&core).await.visibility.map(|v| json!(v)), Some(stored(&phone, "visibility")));
        assert_ne!(stored(&phone, "visibility"), "FRIENDS", "{first:?} {second:?}");
    }
}

#[tokio::test]
async fn a_narrowing_is_saved_although_the_rest_is_refused() {
    // The API saves it with the refusal. An older one does not, and then the phone sends it alone.
    for is_older in [false, true] {
        let (phone, core) = with_post("FRIENDS").await;
        phone.server.with(|s| s.is_older = is_older);
        phone.server.with(|s| s.posts[0]["wordsRevision"] = 2.into());
        let both = UpdatePostRequest {
            caption: Some("mine".into()),
            words_revision: Some(1),
            ..audience(1, OnlyMe)
        };
        assert_eq!(ipc(core.update_post(both).await.unwrap_err()), (ErrorCode::Conflict, WORDS.into()));
        assert_eq!(
            (stored(&phone, "visibility"), stored(&phone, "caption")),
            (json!("ONLY_ME"), json!("old"))
        );
        // A wider choice is not sent alone.
        let both = UpdatePostRequest {
            caption: Some("mine".into()),
            words_revision: Some(1),
            ..audience(2, Friends)
        };
        assert_eq!(ipc(core.update_post(both).await.unwrap_err()).1, WORDS);
        assert_eq!(stored(&phone, "visibility"), "ONLY_ME");

        phone.server.with(|s| s.profiles.get_mut(&user(1)).unwrap()["privacyRevision"] = 7.into());
        let mixed = UpdateProfileRequest { searchable: Some(false), ..default(1, Friends) };
        assert_eq!(ipc(core.update_profile(mixed).await.unwrap_err()).1, PRIVACY);
        let now = (stored_me(&phone, "searchable"), stored_me(&phone, "defaultVisibility"));
        assert_eq!(now, (json!(false), json!("ONLY_ME")));
        assert_eq!(phone.server.seen("PATCH").len(), if is_older { 5 } else { 3 });
    }
}

/// The app stops before it hears the refusal, so it cannot send anything more.
#[tokio::test]
async fn a_narrowing_with_outdated_words_is_saved_although_the_app_stops() {
    let (phone, core) = with_post("FRIENDS").await;
    phone.server.with(|s| s.posts[0]["wordsRevision"] = 2.into());
    phone.server.fault("GET /posts", Fault::Slow(60_000));
    let both =
        UpdatePostRequest { caption: Some("mine".into()), words_revision: Some(1), ..audience(1, OnlyMe) };
    tokio::time::timeout(Duration::from_millis(300), core.update_post(both)).await.unwrap_err();
    assert_eq!(phone.server.seen("GET /posts").len(), 1);
    drop(core);
    assert_eq!((stored(&phone, "visibility"), stored(&phone, "caption")), (json!("ONLY_ME"), json!("old")));
    assert_eq!(read(&phone.start().await).await.visibility, Some(OnlyMe));
}

/// The answer to the first choice is slow. Meanwhile a second one, for more people, is lost.
#[tokio::test]
async fn an_earlier_choice_that_ends_does_not_hide_that_a_later_one_was_lost() {
    for first_fails in [false, true] {
        let (phone, core) = with_post("ONLY_ME").await;
        // The first one is answered late, or it is refused late and changes nothing.
        phone
            .server
            .fault("PATCH /posts", if first_fails { Fault::SlowBusy(200) } else { Fault::SlowAnswer(200) });
        let later = async {
            tokio::time::sleep(Duration::from_millis(50)).await;
            let revision = if first_fails { 1 } else { 2 };
            phone.server.fault("PATCH /posts", Fault::Before(502));
            phone.server.fault("GET /posts", Fault::Before(502));
            core.update_post(audience(revision, Friends)).await.unwrap_err();
            phone.server.seen("PATCH /posts")[1].clone()
        };
        let (_, lost) = tokio::join!(core.update_post(audience(1, CloseFriends)), later);
        let shown = read(&core).await.visibility;
        phone.server.arrive(&lost);
        assert_eq!(shown.map(|v| json!(v)), Some(stored(&phone, "visibility")), "{first_fails}");
    }
}

#[tokio::test]
async fn an_outdated_wider_choice_is_left_to_the_person() {
    let (phone, core) = with_post("ONLY_ME").await;
    phone.server.with(|s| s.posts[0]["privacyRevision"] = 2.into());
    assert_eq!(ipc(core.update_post(audience(1, Friends)).await.unwrap_err()).1, PRIVACY);
    assert_eq!(phone.server.seen("PATCH /posts").len(), 1);
    // The state that decides about a refusal cannot be read, or the post is gone.
    phone.server.fault("GET /posts", Fault::Before(502));
    assert_eq!(ipc(core.update_post(audience(1, Friends)).await.unwrap_err()).0, ErrorCode::Offline);
    phone.server.with(|s| s.posts.clear());
    assert_eq!(ipc(core.update_post(audience(1, Friends)).await.unwrap_err()).0, ErrorCode::NotFound);
}

/// Attacks 3 and 4: an answer from before a choice arrives after it.
#[tokio::test]
async fn an_answer_that_is_older_than_the_choice_is_not_believed() {
    let (phone, core) = with_post("ONLY_ME").await;
    phone.server.fault("GET /me", Fault::SlowAnswer(300));
    phone.server.fault("GET /posts", Fault::SlowAnswer(300));
    let choose = async {
        while phone.server.seen("GET /posts").is_empty() || phone.server.seen("GET /me").is_empty() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
        core.update_profile(default(1, Friends)).await.unwrap();
        core.update_post(audience(1, Friends)).await.unwrap();
    };
    phone.server.with(|s| s.seen.clear());
    let (me, post, ()) = tokio::join!(seen_me(&core), read(&core), choose);
    assert_eq!((me, post.visibility), ((Friends, true), Some(Friends)));
    // The copy on the phone is the newer one as well.
    phone.server.cut().await;
    let saved = core.my_profile().await.unwrap();
    assert_eq!((saved.profile.default_visibility, saved.saved_at_ms.is_some()), (Friends, true));
}

/// Attack 3 with a choice that still waits in the core for an earlier one.
#[tokio::test]
async fn a_choice_that_waits_makes_the_saved_copy_uncertain() {
    let (phone, core) = with_post("ONLY_ME").await;
    core.my_profile().await.unwrap();
    // The first one is refused as unclear, and settling it is slow.
    phone.server.fault("PATCH /me", Fault::Before(502));
    phone.server.fault("GET /me", Fault::Slow(400));
    let look = async {
        tokio::time::sleep(Duration::from_millis(150)).await;
        phone.server.cut().await;
        assert!(!core.my_profile().await.unwrap().privacy_known);
        phone.server.connect().await;
    };
    let second = async {
        tokio::time::sleep(Duration::from_millis(100)).await;
        core.update_profile(UpdateProfileRequest { searchable: Some(true), ..default(1, CloseFriends) }).await
    };
    let _ = tokio::join!(core.update_profile(default(1, Friends)), second, look);
}
