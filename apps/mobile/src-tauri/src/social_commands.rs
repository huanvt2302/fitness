//! Commands that only pass a request to the core: sign-in, people, posts, settings and account deletion.

use fitness_contracts::{
    Comment, CommentPageRequest, CommentRequest, CreateCommentRequest, CreateProfileRequest, DraftRequest,
    Feed, Invite, InviteCodeRequest, MyProfile, OwnProfile, Page, PageRequest, PendingPost, PeopleRequest,
    Person, Post, PostRequest, PostToggleRequest, PublishRequest, Relationship, ReportRequest,
    RespondRequest, SearchRequest, SessionState, SetAvatarRequest, SetReactionRequest, Settings,
    UpdatePostRequest, UpdateProfileRequest, UserPageRequest, UserProfile, UserRequest, UserToggleRequest,
};
use fitness_mobile_core::MobileCore;
use tauri::{AppHandle, State};

use crate::{
    android,
    commands::{Reply, failed},
};

/// `command => method of the core`.
macro_rules! forward {
    ($($command:ident => $method:ident($($request:ident: $kind:ty)?) -> $answer:ty;)+) => { $(
        #[tauri::command]
        pub async fn $command(core: State<'_, MobileCore>, $($request: $kind)?) -> Reply<$answer> {
            core.$method($($request)?).await.map_err(failed)
        }
    )+ };
}

forward! {
    auth_sign_in_google => sign_in_google() -> Option<SessionState>;
    auth_sign_out => sign_out() -> ();

    profile_create => create_profile(request: CreateProfileRequest) -> MyProfile;
    profile_me => my_profile() -> OwnProfile;
    profile_update => update_profile(request: UpdateProfileRequest) -> MyProfile;
    profile_set_avatar => set_avatar(request: SetAvatarRequest) -> MyProfile;
    profile_get => profile(request: UserRequest) -> UserProfile;

    friends_search => search_people(request: SearchRequest) -> Vec<Person>;
    friends_list => list_people(request: PeopleRequest) -> Page<Person>;
    friends_request => request_friend(request: UserRequest) -> Relationship;
    friends_respond => respond_to_request(request: RespondRequest) -> Relationship;
    friends_cancel => cancel_request(request: UserRequest) -> Relationship;
    friends_remove => remove_friend(request: UserRequest) -> Relationship;
    friends_set_close => set_close_friend(request: UserToggleRequest) -> Relationship;
    friends_set_blocked => set_blocked(request: UserToggleRequest) -> Relationship;
    invite_create => create_invite() -> Invite;
    invite_cancel_all => cancel_invites() -> ();
    invite_accept => accept_invite(request: InviteCodeRequest) -> UserProfile;

    media_discard => discard_draft(request: DraftRequest) -> ();
    feed_list => feed(request: PageRequest) -> Feed;
    post_list => posts_of(request: UserPageRequest) -> Page<Post>;
    post_get => post(request: PostRequest) -> Post;
    post_publish => publish(request: PublishRequest) -> PendingPost;
    post_pending => pending_posts() -> Vec<PendingPost>;
    post_retry => retry_post(request: PostRequest) -> PendingPost;
    post_cancel => cancel_post(request: PostRequest) -> ();
    post_update => update_post(request: UpdatePostRequest) -> Post;
    post_delete => delete_post(request: PostRequest) -> ();
    post_set_hidden => set_post_hidden(request: PostToggleRequest) -> ();
    comment_list => comments(request: CommentPageRequest) -> Page<Comment>;
    comment_create => create_comment(request: CreateCommentRequest) -> Comment;
    comment_delete => delete_comment(request: CommentRequest) -> ();
    reaction_set => set_reaction(request: SetReactionRequest) -> Post;
    report_create => report(request: ReportRequest) -> ();

    account_delete_content => delete_content() -> bool;
    account_delete => delete_account() -> bool;
}

/// Works before sign-in.
#[tauri::command]
pub async fn settings_get(core: State<'_, MobileCore>) -> Reply<Settings> {
    Ok(core.settings())
}

#[tauri::command]
pub async fn settings_update(
    app: AppHandle,
    core: State<'_, MobileCore>,
    request: Settings,
) -> Reply<Settings> {
    let settings = core.update_settings(request).map_err(failed)?;
    android::show_theme(&app, settings.theme).await;
    Ok(settings)
}
