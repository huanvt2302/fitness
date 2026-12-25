//! Profiles, friends, the feed, comments and reports. Text is checked here before anything is sent.

use std::sync::Arc;

use fitness_contracts::{
    Comment, CommentPageRequest, CommentRequest, CreateCommentRequest, CreateProfileRequest, ErrorCode, Feed,
    Invite, InviteCodeRequest, MyProfile, OwnProfile, Page, PageRequest, PeopleRequest, Person, Post,
    PostRequest, PostToggleRequest, PostVisibility, Relationship, ReportRequest, RespondRequest,
    SearchRequest, SessionState, SetAvatarRequest, SetReactionRequest, UpdatePostRequest,
    UpdateProfileRequest, UserPageRequest, UserProfile, UserRequest, UserToggleRequest,
    rest::{CreateCommentBody, CreateProfileBody, MediaIdBody, ReactionBody, UpdatePostBody},
};
use fitness_domain::{ValidationError, social};
use jiff::{Timestamp, civil::Date, tz::TimeZone};
use reqwest::Method;
use serde::{Serialize, de::DeserializeOwned};
use uuid::Uuid;

use crate::{
    Account, CoreError, MobileCore, Storage, accounts,
    api::{Call, Http},
    copies::{self, FEED},
    core::locked,
    files,
    journey::{OWN_POSTS, forget_photo},
    pictures,
};

/// Keys of `social_cache`. The feed is in `copies.rs`, and unanswered privacy choices are in `privacy.rs`.
const PROFILE: &str = "me";
/// Present after the server has answered that there is no profile.
const NO_PROFILE: &str = "no-profile";

pub async fn cached<T: DeserializeOwned>(
    storage: &Storage,
    key: &str,
) -> Result<Option<(T, i64)>, CoreError> {
    let row: Option<(String, i64)> =
        sqlx::query_as("SELECT value_json, saved_at_ms FROM social_cache WHERE key = ?1")
            .bind(key)
            .fetch_optional(storage.reader())
            .await?;
    // A copy from another version of the app is as good as none.
    Ok(row.and_then(|(text, saved)| Some((serde_json::from_str(&text).ok()?, saved))))
}

pub async fn cache(
    storage: &Storage,
    key: &str,
    value: &impl Serialize,
    now_ms: i64,
) -> Result<(), CoreError> {
    let text = serde_json::to_string(value).map_err(|_| CoreError::Corrupt("copy"))?;
    sqlx::query("INSERT OR REPLACE INTO social_cache (key, value_json, saved_at_ms) VALUES (?1, ?2, ?3)")
        .bind(key)
        .bind(text)
        .bind(now_ms)
        .execute(storage.writer())
        .await?;
    Ok(())
}

pub async fn uncache(storage: &Storage, key: &str) -> Result<(), CoreError> {
    sqlx::query("DELETE FROM social_cache WHERE key = ?1").bind(key).execute(storage.writer()).await?;
    Ok(())
}

pub(crate) fn is_missing(error: &CoreError) -> bool {
    matches!(error, CoreError::Refused { status: 404, code: ErrorCode::NotFound, .. })
}

// Profile

impl MobileCore {
    pub async fn create_profile(&self, request: CreateProfileRequest) -> Result<MyProfile, CoreError> {
        let account = self.signed_in().await?;
        let username = social::username(&request.username)?;
        let display_name = social::display_name(&request.display_name)?;
        // The birth date is used here only. It is not stored and not sent.
        social::confirm_adult(&request.birth_date, self.today()?)?;
        if !request.accepts_terms {
            return Err(ValidationError { field: "acceptsTerms", reason: "required" }.into());
        }
        let body = CreateProfileBody {
            username,
            display_name,
            adult_confirmed: true,
            terms_version: social::TERMS_VERSION.to_owned(),
        };
        let result = match self.call(&account, Call::post("/me").body(&body)?).await {
            // The profile exists already, with other values: an earlier answer was lost.
            Err(CoreError::Refused { status: 409, fields, .. }) if fields.is_empty() => {
                self.call(&account, Call::get("/me")).await
            }
            result => result,
        };
        self.keep_profile(&account, result).await
    }

    pub async fn my_profile(&self) -> Result<OwnProfile, CoreError> {
        let account = self.signed_in().await?;
        let result = self.call(&account, Call::get("/me")).await;
        match self.keep_profile(&account, result).await {
            Ok(profile) => {
                let (profile, privacy_known) = self.settled(&account, (), profile).await?;
                Ok(OwnProfile { profile, saved_at_ms: None, privacy_known })
            }
            Err(error) if error.is_offline() => {
                let saved: Option<(MyProfile, i64)> = cached(&account.storage, PROFILE).await?;
                let (profile, saved) = saved.ok_or(error)?;
                let may_change = self.may_still_change(&account, "/me", profile.privacy_revision).await?;
                Ok(OwnProfile { profile, saved_at_ms: Some(saved), privacy_known: !may_change })
            }
            Err(error) => Err(error),
        }
    }

    pub async fn update_profile(&self, request: UpdateProfileRequest) -> Result<MyProfile, CoreError> {
        let account = self.signed_in().await?;
        if request.default_visibility == Some(PostVisibility::SelectedGroup) {
            return Err(ValidationError { field: "defaultVisibility", reason: "invalid" }.into());
        }
        let display_name = request.display_name.as_deref().map(social::display_name).transpose()?;
        let bio = request.bio.as_deref().map(social::bio).transpose()?.map(Option::unwrap_or_default);
        let body = UpdateProfileRequest { display_name, bio, ..request };
        self.change(&account, (), body).await
    }

    pub async fn set_avatar(&self, request: SetAvatarRequest) -> Result<MyProfile, CoreError> {
        let account = self.signed_in().await?;
        let call = match request.draft_id {
            None => Call::delete("/me/avatar"),
            Some(draft) => {
                let bytes = files::read(&account.draft_file(draft))?.ok_or(CoreError::NotFound)?;
                let media_id = Uuid::now_v7();
                self.upload_media(&account, media_id, bytes).await?;
                Call::new(Method::PUT, "/me/avatar").body(&MediaIdBody { media_id })?
            }
        };
        let result = self.call(&account, call).await;
        let profile = self.keep_profile(&account, result).await?;
        if let Some(draft) = request.draft_id {
            self.log("delete a used draft", files::remove(&account.draft_file(draft)));
        }
        Ok(profile)
    }

    pub(crate) async fn keep_profile(
        &self,
        account: &Arc<Account>,
        result: Result<MyProfile, CoreError>,
    ) -> Result<MyProfile, CoreError> {
        self.remember_profile(account, &result).await?;
        result
    }

    /// Asks with a given token, outside of the usual renewal.
    pub(crate) async fn ask_profile(
        &self,
        http: &Http,
        account: &Arc<Account>,
        token: &str,
    ) -> Result<MyProfile, CoreError> {
        let result = http.api(&Call::get("/me"), token).await;
        self.keep_profile(account, result).await
    }

    /// Saves the profile, or that there is none. Other failures say nothing about it.
    pub(crate) async fn remember_profile(
        &self,
        account: &Arc<Account>,
        result: &Result<MyProfile, CoreError>,
    ) -> Result<(), CoreError> {
        let (storage, now) = (&account.storage, self.0.clock.wall_ms());
        let _turn = account.keeping.lock().await;
        let has_none = match result {
            Ok(_) => false,
            Err(error) if is_missing(error) => true,
            Err(_) => return Ok(()),
        };
        self.log("forget a deletion request", accounts::not_deleting(&self.0.dir, account.id));
        let had_none = self.session_state(account).await? == SessionState::NeedsProfile;
        if let Ok(profile) = result {
            if account.is_newest("/me".into(), profile.privacy_revision, profile.words_revision) {
                cache(storage, PROFILE, profile, now).await?;
            }
            uncache(storage, NO_PROFILE).await?;
        } else {
            // A new profile begins with new revisions.
            locked(&account.revisions).remove("/me");
            cache(storage, NO_PROFILE, &true, now).await?;
        }
        if had_none != has_none {
            self.session_changed(None);
        }
        Ok(())
    }

    pub(crate) async fn session_state(&self, account: &Arc<Account>) -> Result<SessionState, CoreError> {
        let none: Option<(bool, i64)> = cached(&account.storage, NO_PROFILE).await?;
        Ok(if none.is_some() { SessionState::NeedsProfile } else { SessionState::SignedIn })
    }

    fn today(&self) -> Result<Date, CoreError> {
        let now =
            Timestamp::from_millisecond(self.0.clock.wall_ms()).map_err(|_| CoreError::Corrupt("time"))?;
        Ok(now.to_zoned_datetime(TimeZone::system()).date())
    }
}

// People

impl MobileCore {
    pub async fn profile(&self, request: UserRequest) -> Result<UserProfile, CoreError> {
        self.ask(Call::get(format!("/users/{}", request.user_id))).await
    }

    pub async fn search_people(&self, request: SearchRequest) -> Result<Vec<Person>, CoreError> {
        let prefix = social::search_prefix(&request.query)?;
        self.ask(Call::get("/users").query("query", Some(prefix))).await
    }

    pub async fn list_people(&self, request: PeopleRequest) -> Result<Page<Person>, CoreError> {
        let filter = serde_json::to_value(request.filter).map_err(|_| CoreError::Unexpected("request"))?;
        self.ask(Call::get("/people").query("filter", filter.as_str()).query("cursor", request.cursor)).await
    }

    pub async fn request_friend(&self, request: UserRequest) -> Result<Relationship, CoreError> {
        self.ask(Call::post(format!("/friend-requests/{}", request.user_id))).await
    }

    pub async fn respond_to_request(&self, request: RespondRequest) -> Result<Relationship, CoreError> {
        let answer = if request.accept { "accept" } else { "decline" };
        self.ask(Call::post(format!("/friend-requests/{}/{answer}", request.user_id))).await
    }

    pub async fn cancel_request(&self, request: UserRequest) -> Result<Relationship, CoreError> {
        self.ask(Call::delete(format!("/friend-requests/{}", request.user_id))).await
    }

    pub async fn remove_friend(&self, request: UserRequest) -> Result<Relationship, CoreError> {
        let account = self.signed_in().await?;
        let result = self.call(&account, Call::delete(format!("/friends/{}", request.user_id))).await?;
        self.forget_person(&account, request.user_id).await?;
        Ok(result)
    }

    pub async fn set_close_friend(&self, request: UserToggleRequest) -> Result<Relationship, CoreError> {
        self.ask(Call::switch(format!("/close-friends/{}", request.user_id), request.on)).await
    }

    pub async fn set_blocked(&self, request: UserToggleRequest) -> Result<Relationship, CoreError> {
        let account = self.signed_in().await?;
        let call = Call::switch(format!("/blocks/{}", request.user_id), request.on);
        let result = self.call(&account, call).await?;
        if request.on {
            self.forget_person(&account, request.user_id).await?;
        }
        Ok(result)
    }

    pub async fn create_invite(&self) -> Result<Invite, CoreError> {
        self.ask(Call::post("/invites")).await
    }

    pub async fn cancel_invites(&self) -> Result<(), CoreError> {
        self.ask(Call::delete("/invites")).await
    }

    pub async fn accept_invite(&self, request: InviteCodeRequest) -> Result<UserProfile, CoreError> {
        let code = social::invite_code(&request.code)?;
        self.ask(Call::post("/invites/accept").body(&InviteCodeRequest { code })?).await
    }

    pub(crate) async fn ask<T: DeserializeOwned>(&self, call: Call) -> Result<T, CoreError> {
        let account = self.signed_in().await?;
        self.call(&account, call).await
    }
}

// Posts

impl MobileCore {
    /// The first page is saved, and shown again while the phone is offline. Posts of others end after 7 days.
    pub async fn feed(&self, request: PageRequest) -> Result<Feed, CoreError> {
        let account = self.signed_in().await?;
        let first = request.cursor.is_none();
        let call = Call::get("/feed").query("cursor", request.cursor);
        match self.call::<Page<Post>>(&account, call).await {
            Ok(mut page) => {
                page.items.iter_mut().for_each(Post::name_group_audience);
                account.note_own(&page.items);
                if first {
                    copies::save(&account, &*self.0.clock, FEED, &page).await?;
                }
                let items = self.settled_posts(&account, page.items).await?;
                Ok(Feed { items, next_cursor: page.next_cursor, saved_at_ms: None })
            }
            Err(error) if first && error.is_offline() => {
                copies::delete_expired(&account, &*self.0.clock).await?;
                let saved: Option<(Page<Post>, i64)> = cached(&account.storage, FEED).await?;
                let (mut page, saved) = saved.ok_or(error)?;
                account.note_own(&page.items);
                for post in &mut page.items {
                    if let Some(revision) = post.privacy_revision
                        && self.may_still_change(&account, &post_path(post.id), revision).await?
                    {
                        post.visibility = None;
                    }
                }
                Ok(Feed { items: page.items, next_cursor: page.next_cursor, saved_at_ms: Some(saved) })
            }
            Err(error) => Err(error),
        }
    }

    pub async fn posts_of(&self, request: UserPageRequest) -> Result<Page<Post>, CoreError> {
        let account = self.signed_in().await?;
        let call = Call::get(format!("/users/{}/posts", request.user_id)).query("cursor", request.cursor);
        self.post_page(&account, call).await
    }

    pub(crate) async fn post_page(
        &self,
        account: &Arc<Account>,
        call: Call,
    ) -> Result<Page<Post>, CoreError> {
        let mut page: Page<Post> = self.call(account, call).await?;
        page.items.iter_mut().for_each(Post::name_group_audience);
        account.note_own(&page.items);
        Ok(Page { items: self.settled_posts(account, page.items).await?, ..page })
    }

    async fn settled_posts(&self, account: &Arc<Account>, posts: Vec<Post>) -> Result<Vec<Post>, CoreError> {
        let mut settled = Vec::with_capacity(posts.len());
        for post in posts {
            settled.push(self.settled(account, post.id, post).await?.0);
        }
        Ok(settled)
    }

    pub async fn post(&self, request: PostRequest) -> Result<Post, CoreError> {
        self.show_post(request.post_id, Call::get(post_path(request.post_id))).await
    }

    pub async fn update_post(&self, request: UpdatePostRequest) -> Result<Post, CoreError> {
        let caption = request.caption.as_deref().map(social::caption).transpose()?;
        let body = UpdatePostBody {
            words_revision: request.words_revision,
            caption: caption.map(Option::unwrap_or_default),
            privacy_revision: request.privacy_revision,
            visibility: request.visibility,
        };
        let account = self.signed_in().await?;
        self.change(&account, request.post_id, body).await
    }

    /// A post that is gone already counts as deleted.
    pub async fn delete_post(&self, request: PostRequest) -> Result<(), CoreError> {
        let account = self.signed_in().await?;
        match self.call::<()>(&account, Call::delete(post_path(request.post_id))).await {
            Err(error) if !is_missing(&error) => return Err(error),
            _ => {}
        }
        self.drop_post(&account, request.post_id).await?;
        self.forget_post(&account, request.post_id).await
    }

    pub async fn set_post_hidden(&self, request: PostToggleRequest) -> Result<(), CoreError> {
        let account = self.signed_in().await?;
        let call = Call::switch(format!("{}/hidden", post_path(request.post_id)), request.on);
        self.call::<()>(&account, call).await?;
        if request.on {
            self.forget_post(&account, request.post_id).await?;
        }
        Ok(())
    }

    pub async fn set_reaction(&self, request: SetReactionRequest) -> Result<Post, CoreError> {
        let path = format!("{}/reaction", post_path(request.post_id));
        let call = match request.kind {
            Some(kind) => Call::new(Method::PUT, path).body(&ReactionBody { kind })?,
            None => Call::delete(path),
        };
        self.show_post(request.post_id, call).await
    }

    async fn show_post(&self, id: Uuid, call: Call) -> Result<Post, CoreError> {
        let account = self.signed_in().await?;
        let post = self.ask_about_post(&account, id, call).await?;
        Ok(self.settled(&account, id, post).await?.0)
    }

    /// Keeps the saved feed in step with the answer: a changed post replaces its copy, and a post that is not
    /// permitted any more loses it.
    pub(crate) async fn ask_about_post(
        &self,
        account: &Arc<Account>,
        id: Uuid,
        call: Call,
    ) -> Result<Post, CoreError> {
        let mut result = self.call::<Post>(account, call).await;
        if let Ok(post) = &mut result {
            post.name_group_audience();
        }
        match &result {
            Ok(new) => {
                account.note_own([new]);
                let is_newest = match (new.privacy_revision, new.words_revision) {
                    (Some(privacy), Some(words)) => account.is_newest(post_path(id), privacy, words),
                    _ => true,
                };
                if is_newest {
                    copies::change_feed(account, |posts| {
                        posts.iter_mut().filter(|p| p.id == new.id).for_each(|p| *p = new.clone());
                    })
                    .await?;
                }
            }
            Err(error) if is_missing(error) => self.forget_post(account, id).await?,
            Err(_) => {}
        }
        result
    }

    async fn forget_person(&self, account: &Arc<Account>, id: Uuid) -> Result<(), CoreError> {
        account.delete_pictures(&pictures::avatar_prefix(id))?;
        // A saved picture does not say whose post it belongs to. The others can be downloaded again.
        account.delete_pictures(pictures::POST)?;
        self.forget_groups(account).await?;
        copies::change_feed(account, |posts| posts.retain(|post| post.author.id != id)).await
    }

    pub(crate) async fn forget_post(&self, account: &Arc<Account>, id: Uuid) -> Result<(), CoreError> {
        account.delete_pictures(&pictures::post_prefix(id))?;
        self.forget_choice(account, id).await?;
        forget_photo(&account.storage, id).await?;
        copies::change_feed(account, |posts| posts.retain(|post| post.id != id)).await
    }

    /// After all content was deleted: the saved feed, groups, photos of the journey and every saved picture.
    pub(crate) async fn forget_everything_seen(&self, account: &Arc<Account>) -> Result<(), CoreError> {
        uncache(&account.storage, FEED).await?;
        uncache(&account.storage, OWN_POSTS).await?;
        sqlx::query("DELETE FROM own_posts").execute(account.storage.writer()).await?;
        self.forget_groups(account).await?;
        account.delete_pictures("")
    }
}

pub fn post_path(id: Uuid) -> String {
    format!("/posts/{id}")
}

// Comments and reports

impl MobileCore {
    pub async fn comments(&self, request: CommentPageRequest) -> Result<Page<Comment>, CoreError> {
        let path = format!("{}/comments", post_path(request.post_id));
        self.ask(Call::get(path).query("cursor", request.cursor)).await
    }

    pub async fn create_comment(&self, request: CreateCommentRequest) -> Result<Comment, CoreError> {
        let account = self.signed_in().await?;
        let body = social::comment(&request.body)?;
        let key = (request.post_id, body.clone());
        let id = *locked(&self.0.comments).entry(key.clone()).or_insert_with(Uuid::now_v7);
        let call = Call::post(format!("{}/comments", post_path(request.post_id)));
        let result = self.call(&account, call.body(&CreateCommentBody { id, body })?).await;
        // The ID is kept only while it is not known whether the comment arrived.
        if !matches!(&result, Err(error) if !crate::api::is_final(error)) {
            locked(&self.0.comments).remove(&key);
        }
        result
    }

    /// A comment that is gone already counts as deleted.
    pub async fn delete_comment(&self, request: CommentRequest) -> Result<(), CoreError> {
        match self.ask::<()>(Call::delete(format!("/comments/{}", request.comment_id))).await {
            Err(error) if !is_missing(&error) => Err(error),
            _ => Ok(()),
        }
    }

    pub async fn report(&self, request: ReportRequest) -> Result<(), CoreError> {
        let details = request.details.as_deref().map(social::report_details).transpose()?.flatten();
        self.ask(Call::post("/reports").body(&ReportRequest { details, ..request })?).await
    }
}
