#![allow(clippy::unwrap_used, clippy::expect_used)]
mod common;

use common::{
    NOW, Phone,
    fake::{Fault, post},
    user,
};
use fitness_contracts::*;
use fitness_mobile_core::{CoreError, MobileCore};
use serde_json::{Value, json};
use uuid::Uuid;

const POST: Uuid = Uuid::from_u128(0xaa);

fn ipc(error: CoreError) -> (ErrorCode, String) {
    let error = IpcError::from(error);
    (error.code, error.fields.first().map(|f| format!("{}/{}", f.field, f.reason)).unwrap_or_default())
}

fn new_profile(name: &str) -> CreateProfileRequest {
    CreateProfileRequest {
        username: name.into(),
        display_name: " An ".into(),
        birth_date: "1990-02-03".into(),
        accepts_terms: true,
    }
}

async fn without_profile() -> (Phone, MobileCore) {
    let phone = Phone::new().await;
    let core = phone.start().await;
    assert_eq!(core.sign_in_google().await.unwrap(), Some(SessionState::NeedsProfile));
    (phone, core)
}

#[tokio::test]
async fn a_profile_is_checked_on_the_phone_and_the_birth_date_stays_there() {
    let (phone, core) = without_profile().await;
    let base = new_profile("An.Tran");
    for (request, expected) in [
        (CreateProfileRequest { username: "a b".into(), ..base.clone() }, "username/format"),
        (CreateProfileRequest { display_name: " ".into(), ..base.clone() }, "displayName/required"),
        (CreateProfileRequest { birth_date: "2020-01-01".into(), ..base.clone() }, "birthDate/tooYoung"),
        (CreateProfileRequest { birth_date: "soon".into(), ..base.clone() }, "birthDate/format"),
        (CreateProfileRequest { accepts_terms: false, ..base.clone() }, "acceptsTerms/required"),
    ] {
        assert_eq!(
            ipc(core.create_profile(request).await.unwrap_err()),
            (ErrorCode::Validation, expected.into())
        );
    }
    assert!(phone.server.seen("POST /me").is_empty());
    core.create_profile(base).await.unwrap();
    let expected = json!({ "username": "an.tran", "displayName": "An", "adultConfirmed": true,
        "termsVersion": fitness_domain::social::TERMS_VERSION });
    assert_eq!(phone.server.seen("POST /me")[0].body, expected);
    assert!(phone.files_with("1990-02-03").is_empty());
    assert_eq!(core.app_status("1").await.unwrap().session, SessionState::SignedIn);
}

#[tokio::test]
async fn a_taken_name_and_a_lost_answer() {
    let (phone, core) = without_profile().await;
    phone.server.add_profile(user(2), "binh");
    let taken = ipc(core.create_profile(new_profile("binh")).await.unwrap_err());
    assert_eq!(taken, (ErrorCode::Conflict, "username/taken".into()));
    assert_eq!(core.app_status("1").await.unwrap().session, SessionState::NeedsProfile);
    phone.server.fault("POST /me", Fault::After);
    assert_eq!(ipc(core.create_profile(new_profile("anh")).await.unwrap_err()).0, ErrorCode::Offline);
    // The form is sent again, even with another name: the first profile counts.
    assert_eq!(core.create_profile(new_profile("anh2")).await.unwrap().username, "anh");
}

#[tokio::test]
async fn profile_changes_are_never_queued() {
    let (phone, core) = Phone::signed_in().await;
    let change = UpdateProfileRequest {
        revision: 1,
        bio: Some("  ".into()),
        display_name: Some(" New ".into()),
        ..Default::default()
    };
    assert_eq!(core.update_profile(change.clone()).await.unwrap().display_name, "New");
    let sent = &phone.server.seen("PATCH /me")[0].body;
    assert_eq!((sent["bio"].as_str(), sent["displayName"].as_str()), (Some(""), Some("New")));
    let long = UpdateProfileRequest { bio: Some("x".repeat(301)), ..Default::default() };
    assert_eq!(ipc(core.update_profile(long).await.unwrap_err()).1, "bio/tooLong");
    phone.server.cut().await;
    assert_eq!(ipc(core.update_profile(change).await.unwrap_err()).0, ErrorCode::Offline);
    phone.server.connect().await;
    core.my_profile().await.unwrap();
    assert_eq!(phone.server.seen("PATCH /me").len(), 1);
}

#[tokio::test]
async fn people_calls_use_the_routes_of_the_design() {
    let (phone, core) = Phone::signed_in().await;
    let other = user(2);
    let card = json!({ "id": other, "username": "binh", "displayName": "Binh", "avatarVersion": null });
    let relation = json!({ "kind": "NONE", "isCloseFriend": false });
    let person = json!({ "user": card, "relationship": relation });
    let full = json!({ "user": card, "relationship": relation, "bio": null, "preferredActivities": [] });
    for (request, body) in [
        (format!("GET /users/{other}"), &full),
        ("POST /invites/accept".into(), &full),
        ("GET /users".into(), &json!([person])),
        ("GET /people".into(), &json!({ "items": [person], "nextCursor": "c" })),
        (format!("POST /friend-requests/{other}"), &relation),
        (format!("POST /friend-requests/{other}/accept"), &relation),
        (format!("POST /friend-requests/{other}/decline"), &relation),
        (format!("DELETE /friend-requests/{other}"), &relation),
        (format!("DELETE /friends/{other}"), &relation),
        (format!("PUT /close-friends/{other}"), &relation),
        (format!("DELETE /close-friends/{other}"), &relation),
        (format!("DELETE /blocks/{other}"), &relation),
        ("POST /invites".into(), &json!({ "code": "ABCDEFGHJK", "expiresAtMs": 5 })),
        ("DELETE /invites".into(), &Value::Null),
        ("POST /reports".into(), &Value::Null),
    ] {
        phone.server.reply(&request, if body.is_null() { 204 } else { 200 }, body.clone());
    }
    let who = UserRequest { user_id: other };
    core.profile(who.clone()).await.unwrap();
    assert_eq!(core.search_people(SearchRequest { query: " @BINH ".into() }).await.unwrap().len(), 1);
    let list = PeopleRequest { filter: PeopleFilter::CloseFriends, cursor: Some("a&b=c".into()) };
    assert_eq!(core.list_people(list).await.unwrap().next_cursor.as_deref(), Some("c"));
    core.request_friend(who.clone()).await.unwrap();
    core.respond_to_request(RespondRequest { user_id: other, accept: true }).await.unwrap();
    core.respond_to_request(RespondRequest { user_id: other, accept: false }).await.unwrap();
    core.cancel_request(who.clone()).await.unwrap();
    core.remove_friend(who).await.unwrap();
    core.set_close_friend(UserToggleRequest { user_id: other, on: true }).await.unwrap();
    core.set_close_friend(UserToggleRequest { user_id: other, on: false }).await.unwrap();
    core.set_blocked(UserToggleRequest { user_id: other, on: false }).await.unwrap();
    core.create_invite().await.unwrap();
    core.cancel_invites().await.unwrap();
    core.accept_invite(InviteCodeRequest { code: "abcde-fghjk".into() }).await.unwrap();
    assert_eq!(phone.server.seen("POST /invites/accept")[0].body, json!({ "code": "ABCDEFGHJK" }));
    assert_eq!(phone.server.seen("GET /users?")[0].path, "/users?query=binh");
    assert_eq!(phone.server.seen("GET /people")[0].path, "/people?filter=CLOSE_FRIENDS&cursor=a%26b%3Dc");
    core.report(ReportRequest {
        target_kind: ReportTarget::User,
        target_id: other,
        reason: ReportReason::Spam,
        details: Some("  ".into()),
    })
    .await
    .unwrap();
    assert_eq!(phone.server.seen("POST /reports")[0].body["details"], Value::Null);

    // Refused on the phone.
    let before = phone.server.with(|s| s.seen.len());
    assert_eq!(
        ipc(core.search_people(SearchRequest { query: "ab".into() }).await.unwrap_err()).1,
        "query/tooShort"
    );
    let wrong = InviteCodeRequest { code: "0".into() };
    assert_eq!(ipc(core.accept_invite(wrong).await.unwrap_err()).1, "code/format");
    assert_eq!(phone.server.with(|s| s.seen.len()), before);
    // Fields and codes of the API reach the interface.
    phone.server.fault("POST /invites", Fault::Problem(409, "CONFLICT", "code", "limit"));
    assert_eq!(ipc(core.create_invite().await.unwrap_err()), (ErrorCode::Conflict, "code/limit".into()));
}

#[tokio::test]
async fn the_first_feed_page_is_kept_for_offline_use() {
    let (phone, core) = Phone::signed_in().await;
    phone.server.with(|s| s.posts.push(post(&POST.to_string(), user(2), &user(3).to_string(), "hello")));
    let first = PageRequest::default();
    assert_eq!(core.feed(first.clone()).await.unwrap().saved_at_ms, None);
    phone.clock.advance(60);
    phone.server.cut().await;
    let offline = core.feed(first.clone()).await.unwrap();
    assert_eq!((offline.items.len(), offline.saved_at_ms), (1, Some(NOW)));
    let next = PageRequest { cursor: Some("more".into()) };
    assert_eq!(ipc(core.feed(next).await.unwrap_err()).0, ErrorCode::Offline);
    phone.server.connect().await;
    // A failure of the server is an error, not the saved page.
    phone.server.fault("GET /feed", Fault::Before(500));
    assert_eq!(ipc(core.feed(first.clone()).await.unwrap_err()).0, ErrorCode::Internal);

    // A post that is not permitted any more also leaves the saved page.
    phone.server.with(|s| s.posts.clear());
    assert_eq!(ipc(core.post(PostRequest { post_id: POST }).await.unwrap_err()).0, ErrorCode::NotFound);
    phone.server.cut().await;
    assert!(core.feed(first).await.unwrap().items.is_empty());
}

#[tokio::test]
async fn changed_and_hidden_posts_change_the_saved_page() {
    let (phone, core) = Phone::signed_in().await;
    let id = POST.to_string();
    phone.server.with(|s| s.posts.push(post(&id, user(1), &user(3).to_string(), "old")));
    core.feed(PageRequest::default()).await.unwrap();
    let new = post(&id, user(1), &user(3).to_string(), "new");
    phone.server.reply(&format!("PATCH /posts/{id}"), 200, new.clone());
    phone.server.reply(&format!("PUT /posts/{id}/reaction"), 200, new.clone());
    phone.server.reply(&format!("DELETE /posts/{id}/reaction"), 200, new);
    phone.server.reply(&format!("PUT /posts/{id}/hidden"), 204, Value::Null);
    let change =
        UpdatePostRequest { post_id: POST, revision: 4, caption: Some(" ".into()), visibility: None };
    core.update_post(change).await.unwrap();
    let sent = json!({ "revision": 4, "caption": "", "visibility": null });
    assert_eq!(phone.server.seen("PATCH /posts")[0].body, sent);
    core.set_reaction(SetReactionRequest { post_id: POST, kind: Some(ReactionKind::Fire) }).await.unwrap();
    core.set_reaction(SetReactionRequest { post_id: POST, kind: None }).await.unwrap();
    phone.server.cut().await;
    let saved = core.feed(PageRequest::default()).await.unwrap();
    assert_eq!((saved.items[0].caption.as_deref(), saved.saved_at_ms), (Some("new"), Some(NOW)));
    phone.server.connect().await;
    core.set_post_hidden(PostToggleRequest { post_id: POST, on: true }).await.unwrap();
    phone.server.cut().await;
    assert!(core.feed(PageRequest::default()).await.unwrap().items.is_empty());
}

#[tokio::test]
async fn a_comment_with_a_lost_answer_keeps_its_id() {
    let (phone, core) = Phone::signed_in().await;
    let path = format!("POST /posts/{POST}/comments");
    let author = json!({ "id": user(1), "username": "an", "displayName": "An", "avatarVersion": null });
    let comment =
        json!({ "id": user(9), "author": author, "body": "x", "createdAtMs": 1, "canDelete": true });
    phone.server.reply(&path, 201, comment);
    let say = |body: &str| core.create_comment(CreateCommentRequest { post_id: POST, body: body.into() });
    phone.server.fault(&path, Fault::After);
    assert_eq!(ipc(say("well done").await.unwrap_err()).0, ErrorCode::Offline);
    say(" well done ").await.unwrap();
    say("something else").await.unwrap();
    say("well done").await.unwrap();
    phone.server.fault(&path, Fault::Problem(404, "NOT_FOUND", "", ""));
    assert!(say("gone").await.is_err());
    say("gone").await.unwrap();
    let ids: Vec<_> = phone.server.seen(&path).into_iter().map(|s| s.body["id"].clone()).collect();
    assert_eq!(ids[0], ids[1]);
    assert_eq!(ids.iter().map(ToString::to_string).collect::<std::collections::HashSet<_>>().len(), 5);
    assert_eq!(ipc(say(" ").await.unwrap_err()).1, "body/required");
}

#[tokio::test]
async fn nothing_works_while_signed_out() {
    let phone = Phone::new().await;
    let core = phone.start().await;
    assert_eq!(ipc(core.my_profile().await.unwrap_err()).0, ErrorCode::Unauthenticated);
    assert_eq!(ipc(core.feed(PageRequest::default()).await.unwrap_err()).0, ErrorCode::Unauthenticated);
    assert_eq!(ipc(core.pending_posts().await.unwrap_err()).0, ErrorCode::Unauthenticated);
    assert_eq!(ipc(core.delete_account().await.unwrap_err()).0, ErrorCode::Unauthenticated);
    assert!(phone.server.with(|s| s.seen.is_empty()));
}

#[tokio::test]
async fn a_comment_that_is_gone_already_counts_as_deleted() {
    let (phone, core) = Phone::signed_in().await;
    let id = user(7);
    // The first answer was lost, so the second request finds nothing.
    phone.server.fault("DELETE /comments", Fault::Before(502));
    assert_eq!(
        ipc(core.delete_comment(CommentRequest { comment_id: id }).await.unwrap_err()).0,
        ErrorCode::Offline
    );
    core.delete_comment(CommentRequest { comment_id: id }).await.unwrap();
    // A refusal, or a 404 from something in between, is still an error.
    phone.server.fault("DELETE /comments", Fault::Problem(403, "PERMISSION_DENIED", "", ""));
    assert!(core.delete_comment(CommentRequest { comment_id: id }).await.is_err());
    phone.server.fault("DELETE /comments", Fault::Before(404));
    assert!(core.delete_comment(CommentRequest { comment_id: id }).await.is_err());
}

fn audience(revision: i32, default_visibility: PostVisibility) -> UpdateProfileRequest {
    UpdateProfileRequest { revision, default_visibility: Some(default_visibility), ..Default::default() }
}

const OUTDATED: &str = "revision/outdated";

#[tokio::test]
async fn a_repeated_profile_change_succeeds_only_when_the_server_has_exactly_that() {
    let (phone, core) = Phone::signed_in().await;
    phone.server.fault("PATCH /me", Fault::After);
    let narrow = audience(1, PostVisibility::CloseFriends);
    assert_eq!(ipc(core.update_profile(narrow.clone()).await.unwrap_err()).0, ErrorCode::Offline);
    let done = core.update_profile(narrow.clone()).await.unwrap();
    assert_eq!((done.default_visibility, done.revision), (PostVisibility::CloseFriends, 2));

    // Another phone changes it. The older choice is refused, and is never sent again with the new revision.
    core.update_profile(audience(2, PostVisibility::OnlyMe)).await.unwrap();
    let before = phone.server.seen("PATCH /me").len();
    let refused = ipc(core.update_profile(narrow).await.unwrap_err());
    assert_eq!(refused, (ErrorCode::Conflict, OUTDATED.into()));
    let sent = phone.server.seen("PATCH /me");
    assert_eq!((sent.len(), &sent[before].body["revision"]), (before + 1, &json!(1)));
    // Of several values, each one must be there.
    let both = UpdateProfileRequest { bio: Some("about".into()), ..audience(1, PostVisibility::OnlyMe) };
    assert_eq!(ipc(core.update_profile(both).await.unwrap_err()).1, OUTDATED);
    // The current state was read, so the copy on the phone has it.
    phone.server.cut().await;
    let copy = core.my_profile().await.unwrap();
    assert_eq!((copy.profile.default_visibility, copy.profile.revision), (PostVisibility::OnlyMe, 3));
    assert!(copy.saved_at_ms.is_some());
}

#[tokio::test]
async fn every_value_of_a_repeated_profile_change_is_compared() {
    let (phone, core) = Phone::signed_in().await;
    let all = UpdateProfileRequest {
        revision: 1,
        display_name: Some(" New ".into()),
        bio: Some(" ".into()),
        preferred_activities: Some(vec![ActivityKind::Gym]),
        searchable: Some(false),
        default_visibility: Some(PostVisibility::Friends),
    };
    core.update_profile(all.clone()).await.unwrap();
    // The texts are compared as they were sent, not as they were typed.
    assert_eq!(core.update_profile(all.clone()).await.unwrap().revision, 2);
    for (field, other) in [
        ("displayName", json!("Other")),
        ("bio", json!("other")),
        ("preferredActivities", json!([])),
        ("searchable", json!(true)),
        ("defaultVisibility", json!("ONLY_ME")),
    ] {
        let old = phone
            .server
            .with(|s| std::mem::replace(&mut s.profiles.get_mut(&user(1)).unwrap()[field], other));
        assert_eq!(ipc(core.update_profile(all.clone()).await.unwrap_err()).1, OUTDATED, "{field}");
        phone.server.with(|s| s.profiles.get_mut(&user(1)).unwrap()[field] = old);
    }
}

#[tokio::test]
async fn a_repeated_post_change_succeeds_only_when_the_server_has_exactly_that() {
    let (phone, core) = Phone::signed_in().await;
    let id = POST.to_string();
    let mut own = post(&id, user(1), &user(3).to_string(), "old");
    own["visibility"] = "FRIENDS".into();
    own["revision"] = 1.into();
    phone.server.with(|s| s.posts.push(own));
    let change = |revision, caption: Option<&str>, visibility| {
        core.update_post(UpdatePostRequest {
            post_id: POST,
            revision,
            caption: caption.map(Into::into),
            visibility,
        })
    };
    phone.server.fault("PATCH /posts", Fault::After);
    assert_eq!(ipc(change(1, Some(" new "), None).await.unwrap_err()).0, ErrorCode::Offline);
    let done = change(1, Some(" new "), None).await.unwrap();
    assert_eq!((done.caption.as_deref(), done.revision), (Some("new"), Some(2)));

    // Another phone narrows the post. An older request for a wider audience is refused.
    change(2, None, Some(PostVisibility::OnlyMe)).await.unwrap();
    for caption in [None, Some("new")] {
        let refused = ipc(change(2, caption, Some(PostVisibility::Friends)).await.unwrap_err());
        assert_eq!(refused, (ErrorCode::Conflict, OUTDATED.into()));
    }
    assert_eq!(ipc(change(1, Some("else"), None).await.unwrap_err()).1, OUTDATED);
    assert_eq!(phone.server.with(|s| s.posts[0]["visibility"].clone()), "ONLY_ME");
    assert!(phone.server.seen("PATCH /posts").iter().all(|s| s.body["revision"] != 3));

    // Without the current state nobody knows whether an earlier request did it.
    phone.server.fault("GET /posts", Fault::Before(502));
    assert_eq!(ipc(change(1, Some("new"), None).await.unwrap_err()).0, ErrorCode::Offline);
    phone.server.with(|s| s.posts.clear());
    assert_eq!(ipc(change(1, Some("new"), None).await.unwrap_err()).0, ErrorCode::NotFound);
}
