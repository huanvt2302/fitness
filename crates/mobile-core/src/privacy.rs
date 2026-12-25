//! Changes of one's own profile and posts, which have words and an audience (C18).
//!
//! The server always accepts something narrower. A wider choice names the privacy revision that it was based on, and
//! can take effect until the server has reached a higher one. When the answer to a choice is lost, the phone therefore
//! remembers this revision, also when the app is closed. It then sends the audience that the server has now once
//! more, without a revision. That can never widen anything and raises the revision, so the late request is refused.
//! Until then the audience is not known.

use std::sync::{Arc, atomic::Ordering};

use fitness_contracts::{MyProfile, Post, PostVisibility, UpdateProfileRequest, rest::UpdatePostBody};
use reqwest::Method;
use serde::Serialize;
use tokio::sync::MutexGuard;
use uuid::Uuid;

use crate::{
    Account, CoreError, MobileCore,
    api::Call,
    core::locked,
    social::{cache, cached, post_path, uncache},
};

/// The part of a change that is about privacy.
pub(crate) struct Choice {
    revision: Option<i32>,
    /// False when nothing is narrower than what is asked for.
    can_widen: bool,
}

/// Something of one's own that can be changed.
pub(crate) trait Own: Sized + Send + Sync {
    type Key: Copy + Send + Sync;
    type Change: Serialize + Send + Sync;

    fn path(key: Self::Key) -> String;
    /// Asks the server and keeps the copies on the phone in step.
    fn ask(
        core: &MobileCore,
        account: &Arc<Account>,
        key: Self::Key,
        call: Call,
    ) -> impl Future<Output = Result<Self, CoreError>> + Send;
    /// `None` for a post of someone else.
    fn privacy_revision(&self) -> Option<i32>;
    fn has(&self, change: &Self::Change) -> bool;
    /// The part of `change` that makes this narrower, without a revision.
    fn narrowing(&self, change: &Self::Change) -> Option<Self::Change>;
    /// Asks for the privacy values that this has already, without a revision.
    fn same_again(&self) -> Self::Change;
    /// Leaves the audience out, where the type can say that.
    fn without_audience(self) -> Self;
    /// `None` for a change of the words only.
    fn choice(change: &Self::Change) -> Option<Choice>;
}

fn can_widen(asked: Option<PostVisibility>) -> bool {
    asked.is_some_and(|to| to.is_wider_than(PostVisibility::OnlyMe))
}

/// Whether nothing was asked for, or exactly this.
fn is_met<T: PartialEq>(asked: Option<&T>, now: &T) -> bool {
    asked.is_none_or(|asked| asked == now)
}

impl Own for MyProfile {
    type Key = ();
    type Change = UpdateProfileRequest;

    fn path((): ()) -> String {
        "/me".into()
    }

    async fn ask(core: &MobileCore, account: &Arc<Account>, (): (), call: Call) -> Result<Self, CoreError> {
        let result = core.call(account, call).await;
        core.keep_profile(account, result).await
    }

    fn privacy_revision(&self) -> Option<i32> {
        Some(self.privacy_revision)
    }

    fn has(&self, change: &UpdateProfileRequest) -> bool {
        is_met(change.display_name.as_ref(), &self.display_name)
            && is_met(change.bio.as_ref(), self.bio.as_ref().unwrap_or(&String::new()))
            && is_met(change.preferred_activities.as_ref(), &self.preferred_activities)
            && is_met(change.searchable.as_ref(), &self.searchable)
            && is_met(change.default_visibility.as_ref(), &self.default_visibility)
    }

    fn narrowing(&self, change: &UpdateProfileRequest) -> Option<UpdateProfileRequest> {
        let part = UpdateProfileRequest {
            searchable: change.searchable.filter(|on| self.searchable && !on),
            default_visibility: change
                .default_visibility
                .filter(|to| self.default_visibility.is_wider_than(*to)),
            ..Default::default()
        };
        Self::choice(&part).is_some().then_some(part)
    }

    fn same_again(&self) -> UpdateProfileRequest {
        UpdateProfileRequest {
            searchable: Some(self.searchable),
            default_visibility: Some(self.default_visibility),
            ..Default::default()
        }
    }

    fn without_audience(self) -> Self {
        self
    }

    fn choice(change: &UpdateProfileRequest) -> Option<Choice> {
        (change.searchable.is_some() || change.default_visibility.is_some()).then(|| Choice {
            revision: change.privacy_revision,
            can_widen: change.searchable == Some(true) || can_widen(change.default_visibility),
        })
    }
}

impl Own for Post {
    type Key = Uuid;
    type Change = UpdatePostBody;

    fn path(id: Uuid) -> String {
        post_path(id)
    }

    async fn ask(core: &MobileCore, account: &Arc<Account>, id: Uuid, call: Call) -> Result<Self, CoreError> {
        core.ask_about_post(account, id, call).await
    }

    fn privacy_revision(&self) -> Option<i32> {
        self.privacy_revision
    }

    fn has(&self, change: &UpdatePostBody) -> bool {
        is_met(change.caption.as_ref(), self.caption.as_ref().unwrap_or(&String::new()))
            && (change.visibility.is_none() || change.visibility == self.visibility)
    }

    fn narrowing(&self, change: &UpdatePostBody) -> Option<UpdatePostBody> {
        let to = change.visibility.filter(|to| self.visibility.is_some_and(|now| now.is_wider_than(*to)))?;
        Some(UpdatePostBody { visibility: Some(to), ..Default::default() })
    }

    fn same_again(&self) -> UpdatePostBody {
        UpdatePostBody { visibility: self.visibility, ..Default::default() }
    }

    fn without_audience(self) -> Self {
        Self { visibility: None, ..self }
    }

    fn choice(change: &UpdatePostBody) -> Option<Choice> {
        change
            .visibility
            .map(|_| Choice { revision: change.privacy_revision, can_widen: can_widen(change.visibility) })
    }
}

/// The key in `social_cache` of the highest revision with which a choice may still arrive.
fn unanswered(path: &str) -> String {
    format!("unanswered {path}")
}

/// A privacy choice whose request is running or waits for an earlier one.
struct Running {
    account: Arc<Account>,
    path: String,
    /// Set when this choice has noted its revision and no earlier one was unanswered: its number in `noted`.
    first: Option<u64>,
}

impl Drop for Running {
    fn drop(&mut self) {
        let mut running = locked(&self.account.choices);
        if let Some(index) = running.iter().position(|path| *path == self.path) {
            running.swap_remove(index);
        }
    }
}

impl Account {
    fn is_choosing(&self, path: &str) -> bool {
        locked(&self.choices).iter().any(|running| running == path)
    }

    /// False when the server has answered something newer already: this answer was only slower.
    pub(crate) fn is_newest(&self, path: String, privacy: i32, words: i32) -> bool {
        let mut all = locked(&self.revisions);
        let (known_privacy, known_words) = all.entry(path).or_insert((privacy, words));
        if privacy < *known_privacy || words < *known_words {
            return false;
        }
        (*known_privacy, *known_words) = (privacy, words);
        true
    }

    fn is_outrun(&self, path: &str, privacy: i32) -> bool {
        locked(&self.revisions).get(path).is_some_and(|(known, _)| privacy < *known)
    }
}

impl MobileCore {
    /// Sends a change. An unclear or outdated one ends with a look at the current state: everything as asked is a
    /// success, because then only an answer was lost. Otherwise only the person can decide to widen anything again.
    pub(crate) async fn change<T: Own>(
        &self,
        account: &Arc<Account>,
        key: T::Key,
        change: T::Change,
    ) -> Result<T, CoreError> {
        let path = T::path(key);
        let call = Call::new(Method::PATCH, path.clone()).body(&change)?;
        let running = match T::choice(&change) {
            Some(choice) => Some(self.begin(account, path.clone(), choice).await?),
            None => None,
        };
        let result = T::ask(self, account, key, call).await;
        let turn = account.settling.lock().await;
        let is_unclear = matches!(&result, Err(error) if error.is_unclear());
        if let Some(running) = running {
            let first = running.first;
            drop(running);
            // The note can also stand for a choice that began after this one, and whose answer was lost.
            let is_only = first.is_some_and(|number| number == account.noted.load(Ordering::SeqCst));
            if is_only && !is_unclear {
                uncache(&account.storage, &unanswered(&path)).await?;
            }
        }
        let error = match result {
            Ok(now) => return Ok(self.settle(account, key, now, &turn).await?.0),
            Err(error) if is_unclear || error.is_outdated() => error,
            Err(error) => return Err(error),
        };
        let mut now = match T::ask(self, account, key, Call::get(path.clone())).await {
            Ok(now) => now,
            Err(_) if is_unclear => return Err(error),
            Err(error) => return Err(error),
        };
        // A narrower choice never waits for the rest. The server has saved it, unless it is an older one.
        if let (false, Some(part)) = (is_unclear, now.narrowing(&change)) {
            now = T::ask(self, account, key, Call::new(Method::PATCH, path).body(&part)?).await?;
        }
        let is_done = now.has(&change);
        let (now, is_known) = self.settle(account, key, now, &turn).await?;
        if is_done && is_known { Ok(now) } else { Err(error) }
    }

    /// What the server has just answered, and whether a choice of this phone can still change its audience.
    pub(crate) async fn settled<T: Own>(
        &self,
        account: &Arc<Account>,
        key: T::Key,
        now: T,
    ) -> Result<(T, bool), CoreError> {
        let turn = account.settling.lock().await;
        self.settle(account, key, now, &turn).await
    }

    async fn settle<T: Own>(
        &self,
        account: &Arc<Account>,
        key: T::Key,
        mut now: T,
        _turn: &MutexGuard<'_, ()>,
    ) -> Result<(T, bool), CoreError> {
        let path = T::path(key);
        let Some(mut revision) = now.privacy_revision() else { return Ok((now, true)) };
        // Read before a choice ended, and answered after it.
        if account.is_outrun(&path, revision) {
            match T::ask(self, account, key, Call::get(path.clone())).await {
                Ok(newer) => now = newer,
                Err(error) => {
                    tracing::warn!(%error, "an audience was read too early");
                    return Ok((now.without_audience(), false));
                }
            }
            revision = now.privacy_revision().unwrap_or(revision);
        }
        if account.is_choosing(&path) {
            return Ok((now.without_audience(), false));
        }
        if !self.may_still_change(account, &path, revision).await? {
            return Ok((now, true));
        }
        let again = Call::new(Method::PATCH, path.clone()).body(&now.same_again())?;
        match T::ask(self, account, key, again).await {
            Ok(now) => {
                uncache(&account.storage, &unanswered(&path)).await?;
                Ok((now, true))
            }
            Err(error) => {
                tracing::warn!(%error, "an audience is still not known");
                Ok((now.without_audience(), false))
            }
        }
    }

    /// Whether a choice of this phone can still take effect on something with this privacy revision.
    pub(crate) async fn may_still_change(
        &self,
        account: &Arc<Account>,
        path: &str,
        revision: i32,
    ) -> Result<bool, CoreError> {
        let sent: Option<(i32, i64)> = cached(&account.storage, &unanswered(path)).await?;
        Ok(account.is_choosing(path) || sent.is_some_and(|(sent, _)| sent >= revision))
    }

    /// Notes the revision before the request leaves, in case the app stops before the answer.
    async fn begin(
        &self,
        account: &Arc<Account>,
        path: String,
        choice: Choice,
    ) -> Result<Running, CoreError> {
        locked(&account.choices).push(path.clone());
        let mut running = Running { account: account.clone(), path: path.clone(), first: None };
        // While an audience is being sent again, a wider choice waits. Otherwise the older value could follow it and
        // take it back. The narrowest choice never waits, and it can be late without harm.
        let _turn = if choice.can_widen { Some(account.settling.lock().await) } else { None };
        if let (true, Some(revision)) = (choice.can_widen, choice.revision) {
            let key = unanswered(&path);
            let before = cached::<i32>(&account.storage, &key).await?.map(|(revision, _)| revision);
            let number = account.noted.fetch_add(1, Ordering::SeqCst) + 1;
            running.first = before.is_none().then_some(number);
            if before.is_none_or(|before| before < revision) {
                cache(&account.storage, &key, &revision, self.0.clock.wall_ms()).await?;
            }
        }
        Ok(running)
    }

    /// A post that is gone cannot change any more.
    pub(crate) async fn forget_choice(&self, account: &Account, id: Uuid) -> Result<(), CoreError> {
        uncache(&account.storage, &unanswered(&post_path(id))).await
    }
}
