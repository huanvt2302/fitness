//! Sign-in with Google, the session and sign-out. The access token stays in memory.

use std::{sync::Arc, time::Duration};

use aws_lc_rs::{
    digest,
    rand::{SecureRandom, SystemRandom},
};
use fitness_contracts::{MyProfile, SessionState};
use serde::{Deserialize, Serialize};
use tokio::sync::OwnedMutexGuard;
use uuid::Uuid;

use crate::{
    Account, CoreError, IdentityError, MobileCore, Notice, Platform,
    accounts::{self, Step},
    api::{Call, Grant, Http, Proof, RefreshError},
    core::View,
};

pub const SECRET: &str = "session";
/// A token is renewed this long before it ends, so that it does not end on the way to the server.
const EARLY_MS: u64 = 60_000;
/// Signing out must not make the person wait for a bad connection.
const FAREWELL: Duration = Duration::from_secs(5);

/// What the secret storage holds.
#[derive(Serialize, Deserialize)]
struct Saved {
    user: Uuid,
    refresh_token: String,
}

pub struct Session {
    user: Uuid,
    refresh_token: String,
    access_token: Option<String>,
    /// On the clock that also runs while the phone sleeps.
    ends_mono_ms: u64,
    /// A renewed session is saved before it is used. Otherwise a stop would lose it.
    saved: bool,
}

pub enum Slot {
    /// The secret storage has not answered yet.
    Unknown,
    Empty,
    Open(Session),
}

enum TokenError {
    Ended,
    Other(CoreError),
}

impl From<CoreError> for TokenError {
    fn from(error: CoreError) -> Self {
        Self::Other(error)
    }
}

impl Session {
    fn new(grant: Grant, now_mono_ms: u64) -> Self {
        Self {
            user: grant.user.id,
            refresh_token: grant.refresh_token,
            access_token: Some(grant.access_token),
            ends_mono_ms: now_mono_ms + grant.expires_in * 1000,
            saved: false,
        }
    }

    fn valid_token(&self, now_mono_ms: u64) -> Option<&String> {
        self.access_token.as_ref().filter(|_| now_mono_ms + EARLY_MS < self.ends_mono_ms)
    }
}

impl MobileCore {
    /// Returns `None` when the person closed Google's sheet.
    pub async fn sign_in_google(&self) -> Result<Option<SessionState>, CoreError> {
        let http = self.http()?;
        let platform = self.platform().await?;
        match self.signed_in().await {
            Ok(account) => return self.session_state(&account).await.map(Some),
            Err(CoreError::Unauthenticated) => {}
            Err(error) => return Err(error),
        }
        // Not under the gate: Google's sheet can stay open for any time.
        let Some(proof) = self.ask_google(platform).await? else { return Ok(None) };
        let grant = http.sign_in(&proof).await?;
        let _gate = self.0.gate.lock().await;
        if self.view() != View::Out {
            // A second tap was faster. Its session is the one that counts.
            self.revoke(http, &grant.access_token).await;
            return self.session_state(&self.signed_in().await?).await.map(Some);
        }
        let access = grant.access_token.clone();
        let opened = self.enter(http, platform, grant).await;
        if opened.is_err() {
            self.revoke(http, &access).await;
            self.forget_google(platform).await;
        }
        opened.map(Some)
    }

    async fn enter(&self, http: &Http, platform: &Platform, grant: Grant) -> Result<SessionState, CoreError> {
        // Asked first, so that an account that is being deleted does not touch anything on the phone.
        let profile = http.api::<MyProfile>(&Call::get("/me"), &grant.access_token).await;
        if let Err(error) = &profile
            && error.names("account", "deleting")
        {
            return profile.map(|_| SessionState::SignedOut);
        }
        let account = self.open_account(grant.user.id).await?;
        if let Err(error) = self.install(grant).await {
            self.set_view(View::Out);
            self.close(&account, Step::SessionEnded).await;
            return Err(error);
        }
        // Left over from an earlier session. It must not end or delete this one.
        self.log("clear the task", accounts::clear_task(&self.0.dir));
        self.remember_profile(&account, &profile).await?;
        platform.observer.account_opened(&account).await;
        self.session_changed(None);
        self.0.wake.notify_one();
        self.session_state(&account).await
    }

    /// Ends the session on this phone, with or without a connection. Fitness records stay.
    pub async fn sign_out(&self) -> Result<(), CoreError> {
        let platform = self.platform().await?;
        let _gate = self.0.gate.lock().await;
        let account = self.account();
        let mut access = None;
        if let Some(account) = &account {
            account.runs.seal().await?;
            access = tokio::time::timeout(FAREWELL, self.usable_token(account.id, None))
                .await
                .ok()
                .and_then(Result::ok);
            if let Err(error) = accounts::write_task(&self.0.dir, account.id, Step::SignOut) {
                account.runs.unseal().await;
                return Err(error);
            }
        }
        let mut done = self.clear_session().await;
        if let Some(account) = &account {
            done &= self.close(account, Step::SignOut).await;
        }
        if done {
            // Otherwise the next start repeats the cleaning.
            self.log("clear the task", accounts::clear_task(&self.0.dir));
        }
        self.session_changed(None);
        if let (Some(access), Ok(http)) = (access, self.http()) {
            self.revoke(http, &access).await;
        }
        self.forget_google(platform).await;
        Ok(())
    }

    /// Asks Google again and replaces the session, which proves a recent sign-in. Returns `None` when the
    /// person closed Google's sheet.
    pub(crate) async fn confirm_identity(&self, account: &Arc<Account>) -> Result<Option<String>, CoreError> {
        let http = self.http()?;
        let platform = self.platform().await?;
        let Some(proof) = self.ask_google(platform).await? else { return Ok(None) };
        let grant = http.sign_in(&proof).await?;
        let access = grant.access_token.clone();
        if grant.user.id != account.id {
            self.revoke(http, &access).await;
            self.forget_google(platform).await;
            return Err(CoreError::ConflictIn("google", "otherAccount"));
        }
        let old = {
            let _gate = self.0.gate.lock().await;
            if self.view() != View::In(account.id) {
                self.revoke(http, &access).await;
                return Err(CoreError::Unauthenticated);
            }
            let old = self.current_token().await;
            self.install(grant).await?;
            old
        };
        if let Some(old) = old {
            self.revoke(http, &old).await;
        }
        Ok(Some(access))
    }

    /// An access token for the account. `refused` is a token that the API did not accept.
    pub(crate) async fn token(
        &self,
        account: &Arc<Account>,
        refused: Option<&str>,
    ) -> Result<String, CoreError> {
        match self.usable_token(account.id, refused).await {
            Ok(token) => Ok(token),
            Err(TokenError::Other(error)) => Err(error),
            Err(TokenError::Ended) => {
                self.leave_later(account, Step::SessionEnded, Notice::SessionEnded);
                Err(CoreError::Unauthenticated)
            }
        }
    }

    async fn usable_token(&self, user: Uuid, refused: Option<&str>) -> Result<String, TokenError> {
        // Whoever waits here gets the token that the one before has renewed.
        let slot = self.0.session.clone().lock_owned().await;
        let Slot::Open(session) = &*slot else { return Err(CoreError::Unauthenticated.into()) };
        if session.user != user {
            return Err(CoreError::Unauthenticated.into());
        }
        if session.saved
            && let Some(token) = session.valid_token(self.0.clock.mono_ms())
            && refused != Some(token.as_str())
        {
            return Ok(token.clone());
        }
        // In its own task: a caller that stops waiting must not lose a renewed session.
        let core = self.clone();
        tokio::spawn(async move { core.renew(slot).await })
            .await
            .map_err(|_| CoreError::Unexpected("renewal stopped"))?
    }

    async fn renew(&self, mut slot: OwnedMutexGuard<Slot>) -> Result<String, TokenError> {
        let Slot::Open(session) = &mut *slot else { return Err(CoreError::Unauthenticated.into()) };
        let now = self.0.clock.mono_ms();
        // A session that could not be saved the last time is new. Only saving it is left.
        if session.saved || session.valid_token(now).is_none() {
            match self.http()?.refresh(&session.refresh_token).await {
                Ok(grant) if grant.user.id == session.user => *session = Session::new(grant, now),
                Ok(_) => return Err(CoreError::Unexpected("another person's session").into()),
                Err(RefreshError::Temporary(error)) => return Err(error.into()),
                Err(RefreshError::Ended) => {
                    self.empty(&mut slot).await;
                    return Err(TokenError::Ended);
                }
            }
        }
        self.save(session).await?;
        session.access_token.clone().ok_or(CoreError::Unexpected("no token").into())
    }

    async fn save(&self, session: &mut Session) -> Result<(), CoreError> {
        let saved = Saved { user: session.user, refresh_token: session.refresh_token.clone() };
        let text = serde_json::to_string(&saved).map_err(|_| CoreError::Corrupt("session"))?;
        let platform = self.0.platform.get().ok_or(CoreError::Vault)?;
        platform.vault.store(SECRET, &text).await.map_err(|_| CoreError::Vault)?;
        session.saved = true;
        Ok(())
    }

    /// Saves a new session and makes it the current one.
    async fn install(&self, grant: Grant) -> Result<(), CoreError> {
        let mut slot = self.0.session.lock().await;
        let mut session = Session::new(grant, self.0.clock.mono_ms());
        self.save(&mut session).await?;
        self.set_view(View::In(session.user));
        *slot = Slot::Open(session);
        Ok(())
    }

    async fn current_token(&self) -> Option<String> {
        match &*self.0.session.lock().await {
            Slot::Open(session) => session.valid_token(self.0.clock.mono_ms()).cloned(),
            _ => None,
        }
    }

    /// Reads the stored session, once. It counts only for the account that is open.
    pub(crate) async fn load_session(&self) -> Result<(), CoreError> {
        let mut slot = self.0.session.lock().await;
        if !matches!(*slot, Slot::Unknown) {
            return Ok(());
        }
        let platform = self.0.platform.get().ok_or(CoreError::Vault)?;
        let text = platform.vault.load(SECRET).await.map_err(|_| CoreError::Vault)?;
        let saved = text.as_deref().and_then(|text| serde_json::from_str::<Saved>(text).ok());
        match saved.filter(|saved| self.account().is_some_and(|account| account.id == saved.user)) {
            Some(Saved { user, refresh_token }) => {
                self.set_view(View::In(user));
                *slot = Slot::Open(Session {
                    user,
                    refresh_token,
                    access_token: None,
                    ends_mono_ms: 0,
                    saved: true,
                });
            }
            None if text.is_some() => {
                self.empty(&mut slot).await;
            }
            None => {
                self.set_view(View::Out);
                *slot = Slot::Empty;
            }
        }
        Ok(())
    }

    /// Returns false when the stored session could not be deleted.
    pub(crate) async fn clear_session(&self) -> bool {
        self.empty(&mut *self.0.session.lock().await).await
    }

    async fn empty(&self, slot: &mut Slot) -> bool {
        *slot = Slot::Empty;
        self.set_view(View::Out);
        let Some(platform) = self.0.platform.get() else { return false };
        self.log("delete the session", platform.vault.delete(SECRET).await)
    }

    /// The account turned out to be in deletion, by a request from here or from another phone.
    pub(crate) async fn account_is_deleting(&self, account: &Arc<Account>) {
        let step = {
            // Under this lock, only the first of several answers acts.
            let mut slot = self.0.session.lock().await;
            if !matches!(&*slot, Slot::Open(session) if session.user == account.id) {
                return;
            }
            let task = accounts::read_task(&self.0.dir);
            let ours = task.is_some_and(|t| t.account == account.id && t.step == Step::DeletionSent);
            let step = if ours { Step::DeletionAccepted } else { Step::SignOut };
            self.log("save the task", accounts::write_task(&self.0.dir, account.id, step));
            self.empty(&mut slot).await;
            step
        };
        self.leave_later(account, step, Notice::AccountDeleting);
    }

    /// Closes the account of a session that has ended. In its own task, because the caller can be the one
    /// that is sending a post, which closing waits for.
    fn leave_later(&self, account: &Arc<Account>, step: Step, notice: Notice) {
        let (core, account) = (self.clone(), account.clone());
        tokio::spawn(async move {
            let _gate = core.0.gate.lock().await;
            let same = core.account().is_some_and(|open| Arc::ptr_eq(&open, &account));
            if !same || core.view() != View::Out {
                return;
            }
            if core.close(&account, step).await {
                core.log("clear the task", accounts::clear_task(&core.0.dir));
            }
            if step != Step::SessionEnded
                && let Some(platform) = core.0.platform.get()
            {
                core.forget_google(platform).await;
            }
            core.session_changed(Some(notice));
        });
    }

    /// Ends a session at the sign-in service. A failure changes nothing on the phone.
    pub(crate) async fn revoke(&self, http: &Http, access_token: &str) {
        if !matches!(tokio::time::timeout(FAREWELL, http.sign_out(access_token)).await, Ok(Ok(()))) {
            tracing::warn!("a session was not ended at the sign-in service");
        }
    }

    async fn ask_google(&self, platform: &Platform) -> Result<Option<Proof>, CoreError> {
        #[cfg(debug_assertions)]
        if let Some(issuer) = &self.0.settings.dev_issuer {
            return Ok(dev_proof(&self.0.dir, issuer));
        }
        let client = self.0.settings.google_client_id.as_deref();
        let client = client.ok_or(CoreError::Unavailable("signIn", "notConfigured"))?;
        let nonce = random_hex()?;
        let hashed = hex(digest::digest(&digest::SHA256, nonce.as_bytes()).as_ref());
        match platform.identity.google_token(client, &hashed).await {
            Ok(token) => Ok(token.map(|token| Proof { token, nonce, issuer: None })),
            Err(IdentityError::Unavailable) => Err(CoreError::Unavailable("google", "unavailable")),
            Err(IdentityError::Failed) => Err(CoreError::Unexpected("Google sign-in")),
        }
    }
}

/// A token of the local test issuer: one line with the token and one with its nonce.
#[cfg(debug_assertions)]
fn dev_proof(dir: &std::path::Path, issuer: &str) -> Option<Proof> {
    let text = std::fs::read_to_string(dir.join("dev-id-token")).ok()?;
    let mut lines = text.lines().map(str::trim);
    let (token, nonce) = (lines.next()?.to_owned(), lines.next()?.to_owned());
    Some(Proof { token, nonce, issuer: Some(issuer.to_owned()) })
}

fn random_hex() -> Result<String, CoreError> {
    let mut bytes = [0_u8; 32];
    SystemRandom::new().fill(&mut bytes).map_err(|_| CoreError::Unexpected("random"))?;
    Ok(hex(&bytes))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}
