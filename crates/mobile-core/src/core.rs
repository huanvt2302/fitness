//! The one entry point for the interface and for Android services.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex as StdMutex, MutexGuard, OnceLock, PoisonError, RwLock,
        atomic::{AtomicBool, Ordering::SeqCst},
    },
    time::Duration,
};

use async_trait::async_trait;
use fitness_contracts::{AppEvent, AppStatus, SessionState};
use serde::de::DeserializeOwned;
use thiserror::Error;
use tokio::sync::{Mutex, Notify, watch};
use uuid::Uuid;

use crate::{
    Account, Clock, CoreError,
    accounts::{self, Step},
    api::{Call, Http},
    archive, copies,
    session::Slot,
};

const START_LIMIT: Duration = Duration::from_secs(15);
/// The background task looks for work at least this often.
const IDLE: Duration = Duration::from_secs(60 * 60);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("secret storage failed")]
pub struct VaultError;

/// Keeps small secrets encrypted. On Android the key is in the Keystore.
#[async_trait]
pub trait SecretVault: Send + Sync {
    async fn store(&self, name: &str, text: &str) -> Result<(), VaultError>;
    /// `None` when there is none, or when the key was lost.
    async fn load(&self, name: &str) -> Result<Option<String>, VaultError>;
    async fn delete(&self, name: &str) -> Result<(), VaultError>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum IdentityError {
    /// No Google account or no Google Play services on this phone.
    #[error("Google sign-in is not available")]
    Unavailable,
    #[error("Google sign-in failed")]
    Failed,
}

#[async_trait]
pub trait IdentitySource: Send + Sync {
    /// Returns Google's identity token for the nonce, or `None` when the person closed Google's sheet.
    async fn google_token(
        &self,
        client_id: &str,
        hashed_nonce: &str,
    ) -> Result<Option<String>, IdentityError>;
    /// Makes Google show its account chooser at the next sign-in.
    async fn forget(&self) -> Result<(), IdentityError>;
}

/// Follows the open account, for example to set and cancel its reminders. A sign-in or sign-out waits for
/// these calls, so they must not start one themselves.
#[async_trait]
pub trait AccountObserver: Send + Sync {
    /// Also called when the app starts with an account that is signed in.
    async fn account_opened(&self, account: &Arc<Account>);
    async fn account_closed(&self, account: Uuid);
}

pub struct Platform {
    pub vault: Arc<dyn SecretVault>,
    pub identity: Arc<dyn IdentitySource>,
    pub observer: Arc<dyn AccountObserver>,
}

/// Values fixed when the app is built. None of them is secret. Without them, sign-in is not available.
#[derive(Debug, Clone, Default)]
pub struct BuildSettings {
    /// `FITNESS_API_URL`, without `/api/v1`.
    pub api_url: Option<String>,
    /// `FITNESS_AUTH_URL`.
    pub auth_url: Option<String>,
    /// `FITNESS_GOOGLE_CLIENT_ID`: the web client ID.
    pub google_client_id: Option<String>,
    /// `FITNESS_POLICY_URL`: the page with the privacy policy.
    pub policy_url: Option<String>,
    /// `FITNESS_DEV_ISSUER`: identity tokens come from the file `dev-id-token` instead of Google.
    #[cfg(debug_assertions)]
    pub dev_issuer: Option<String>,
}

/// Why the state changed by itself. The interface explains it once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Notice {
    /// The sign-in service ended the session. Fitness records and unsent posts stay.
    SessionEnded,
    /// The account is being deleted, so the person was signed out.
    AccountDeleting,
    /// An interrupted account deletion was not accepted. Nothing was deleted.
    DeletionRefused,
}

impl From<Notice> for AppEvent {
    fn from(notice: Notice) -> Self {
        match notice {
            Notice::SessionEnded => Self::SessionEnded,
            Notice::AccountDeleting => Self::AccountDeleting,
            Notice::DeletionRefused => Self::DeletionRefused,
        }
    }
}

/// Counts changes. A new number means "ask again", so a missed update does no harm.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Changes {
    /// Ask for `app_status`.
    pub session: u64,
    /// Ask for `post_pending`.
    pub posts: u64,
    /// Ask for the plan.
    pub plan: u64,
    /// The app stopped unexpectedly last time.
    pub stopped: bool,
    pub notice: Option<Notice>,
}

/// Who is signed in, readable without waiting for a running refresh.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum View {
    /// The secret storage has not answered yet.
    Unknown,
    Out,
    In(Uuid),
}

pub(crate) struct Inner {
    pub dir: PathBuf,
    pub clock: Arc<dyn Clock>,
    pub settings: BuildSettings,
    pub http: Option<Http>,
    pub platform: OnceLock<Platform>,
    started: watch::Sender<bool>,
    account: RwLock<Option<Arc<Account>>>,
    /// The last account could not be opened, for example because the phone is full.
    pub unopened: AtomicBool,
    view: StdMutex<View>,
    pub session: Mutex<Slot>,
    /// Held while a token is looked up or renewed, so that only one renewal runs.
    pub renewing: Arc<Mutex<()>>,
    /// Held while an account is opened, closed or erased.
    pub gate: Mutex<()>,
    changes: watch::Sender<Changes>,
    pub wake: Arc<Notify>,
    offline: AtomicBool,
    /// IDs of comments whose answer was lost, so that sending the same text again cannot double it.
    pub comments: StdMutex<HashMap<(Uuid, String), Uuid>>,
    /// The same for new groups, challenges and events.
    pub new_ids: StdMutex<HashMap<String, Uuid>>,
    /// The file that is being saved or restored.
    pub transfers: StdMutex<archive::Transfers>,
    /// How many problems the interface has reported since the start.
    pub page_problems: StdMutex<u32>,
}

/// Cheap to clone. All clones share one state.
#[derive(Clone)]
pub struct MobileCore(pub(crate) Arc<Inner>);

pub(crate) fn locked<T>(mutex: &StdMutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl MobileCore {
    /// Opens the account that was used last, without a window, a connection or the secret storage. Android
    /// services need nothing more. The interface also calls [`Self::start`]. Records that cannot be opened do
    /// not stop the app: every command then tries again, and fails with the reason.
    pub async fn open(dir: &Path, clock: Arc<dyn Clock>, settings: BuildSettings) -> Result<Self, CoreError> {
        std::fs::create_dir_all(dir)?;
        if let Err(error) = archive::empty_folder(dir) {
            tracing::error!(%error, "could not empty the transfer folder");
        }
        let opened = accounts::open_last(dir, &clock).await;
        if let Err(error) = &opened {
            tracing::error!(%error, "the records could not be opened");
        }
        let http = match (&settings.api_url, &settings.auth_url) {
            (Some(api), Some(auth)) => {
                Http::new(api, auth).inspect_err(|error| tracing::error!(%error, "addresses not usable")).ok()
            }
            _ => None,
        };
        Ok(Self(Arc::new(Inner {
            dir: dir.to_owned(),
            clock,
            settings,
            http,
            platform: OnceLock::new(),
            started: watch::Sender::new(false),
            unopened: AtomicBool::new(opened.is_err()),
            account: RwLock::new(opened.unwrap_or_default()),
            view: StdMutex::new(View::Unknown),
            session: Mutex::new(Slot::Unknown),
            renewing: Arc::default(),
            gate: Mutex::new(()),
            changes: watch::Sender::new(Changes::default()),
            wake: Arc::new(Notify::new()),
            offline: AtomicBool::new(false),
            comments: StdMutex::new(HashMap::new()),
            new_ids: StdMutex::default(),
            transfers: StdMutex::default(),
            page_problems: StdMutex::new(0),
        })))
    }

    /// Connects Android, finishes an interrupted sign-out or deletion, and continues sending posts. Needs no
    /// connection. Commands wait for it. Calling it again changes nothing.
    pub async fn start(&self, platform: Platform) {
        if self.0.platform.set(platform).is_err() {
            return;
        }
        let Some(platform) = self.0.platform.get() else { return };
        let _gate = self.0.gate.lock().await;
        self.finish_cleaning(platform).await;
        if let Err(error) = self.load_session().await {
            tracing::error!(%error, "the session could not be read");
        }
        let account = self.account();
        match (self.view(), &account) {
            (View::In(_), Some(account)) => platform.observer.account_opened(account).await,
            (View::Out, Some(account)) => {
                self.close(account, Step::SessionEnded).await;
            }
            _ => {}
        }
        self.0.started.send_replace(true);
        self.work_in_background();
    }

    /// `open` has cleaned the files. The secret storage is reachable only now.
    async fn finish_cleaning(&self, platform: &Platform) {
        let step = accounts::read_task(&self.0.dir).map(|task| task.step);
        if self.0.unopened.load(SeqCst) || !matches!(step, Some(Step::SignOut | Step::DeletionAccepted)) {
            return;
        }
        if platform.vault.delete(crate::session::SECRET).await.is_ok() {
            self.forget_google(platform).await;
            self.log("clear the task", accounts::clear_task(&self.0.dir));
        }
    }

    fn work_in_background(&self) {
        let (weak, wake) = (Arc::downgrade(&self.0), self.0.wake.clone());
        tokio::spawn(async move {
            while let Some(inner) = weak.upgrade() {
                let core = Self(inner);
                core.repeat_deletion().await;
                core.delete_expired_copies().await;
                let wait = core.send_due_posts().await;
                drop(core);
                let wait = wait.map_or(IDLE, |wait| wait.min(IDLE));
                let _ = tokio::time::timeout(wait, wake.notified()).await;
            }
        });
    }

    async fn delete_expired_copies(&self) {
        let Ok(account) = self.signed_in().await else { return };
        match copies::delete_expired(&account, &*self.0.clock).await {
            // Signed out meanwhile, which deletes all copies.
            Err(CoreError::Unauthenticated) => {}
            result => {
                self.log("delete old copies", result);
            }
        }
    }

    /// The open account, for Android services and for commands about a run. It can be open while nobody is
    /// signed in: a run that is being recorded keeps it open after its session ended. Everything else that
    /// shows data uses [`Self::signed_in`].
    #[must_use]
    pub fn account(&self) -> Option<Arc<Account>> {
        self.0.account.read().unwrap_or_else(PoisonError::into_inner).clone()
    }

    pub(crate) fn set_account(&self, account: Option<Arc<Account>>) {
        *self.0.account.write().unwrap_or_else(PoisonError::into_inner) = account;
    }

    /// The account of the signed-in person. Works offline.
    pub async fn signed_in(&self) -> Result<Arc<Account>, CoreError> {
        self.platform().await?;
        if self.view() == View::Unknown {
            self.load_session().await?;
        }
        match (self.view(), self.account()) {
            (View::In(id), Some(account)) if account.id == id => Ok(account),
            _ => Err(CoreError::Unauthenticated),
        }
    }

    pub async fn app_status(&self, app_version: &str) -> Result<AppStatus, CoreError> {
        let (schema_version, session) = match self.open_state().await {
            Ok((version, session)) => (Some(version), session),
            // Also when the account was closed in the middle of it.
            Err(CoreError::Unauthenticated) => (None, SessionState::SignedOut),
            Err(error) => return Err(error),
        };
        Ok(AppStatus {
            app_version: app_version.to_owned(),
            schema_version,
            session,
            has_policy: self.policy_url().is_some(),
        })
    }

    async fn open_state(&self) -> Result<(i64, SessionState), CoreError> {
        let account = self.signed_in().await?;
        Ok((account.storage.schema_version().await?, self.session_state(&account).await?))
    }

    /// The address of the privacy policy, if this build has one that is encrypted.
    #[must_use]
    pub fn policy_url(&self) -> Option<&str> {
        self.0.settings.policy_url.as_deref().filter(|url| url.starts_with("https://"))
    }

    /// Hints that the state changed by itself.
    #[must_use]
    pub fn changes(&self) -> watch::Receiver<Changes> {
        self.0.changes.subscribe()
    }

    /// The notice that the interface has not shown yet. Each is given once, also to an interface that opens
    /// after it was made. Look at the start and after every change.
    #[must_use]
    pub fn take_notice(&self) -> Option<Notice> {
        let mut notice = None;
        self.0.changes.send_if_modified(|c| {
            notice = c.notice.take();
            // Taking it is not news.
            false
        });
        notice
    }

    /// Whether to say that the app stopped unexpectedly last time. It is said once.
    #[must_use]
    pub fn take_stopped(&self) -> bool {
        let mut stopped = false;
        self.0.changes.send_if_modified(|c| {
            stopped = std::mem::take(&mut c.stopped);
            false
        });
        stopped
    }

    pub(crate) fn stopped_before(&self) {
        self.0.changes.send_modify(|c| c.stopped = true);
    }

    pub(crate) fn session_changed(&self, notice: Option<Notice>) {
        self.0.changes.send_modify(|c| {
            c.session += 1;
            c.notice = notice;
        });
    }

    pub(crate) fn posts_changed(&self) {
        self.0.changes.send_modify(|c| c.posts += 1);
    }

    /// A reminder was answered outside of the interface.
    pub fn plan_changed(&self) {
        self.0.changes.send_modify(|c| c.plan += 1);
    }

    pub(crate) fn view(&self) -> View {
        *locked(&self.0.view)
    }

    pub(crate) fn set_view(&self, view: View) {
        *locked(&self.0.view) = view;
    }

    pub(crate) fn http(&self) -> Result<&Http, CoreError> {
        self.0.http.as_ref().ok_or(CoreError::Unavailable("signIn", "notConfigured"))
    }

    /// Waits until [`Self::start`] has finished.
    pub(crate) async fn platform(&self) -> Result<&Platform, CoreError> {
        let mut started = self.0.started.subscribe();
        let ready = tokio::time::timeout(START_LIMIT, started.wait_for(|started| *started)).await;
        if !matches!(ready, Ok(Ok(_))) {
            return Err(CoreError::Unexpected("the core has not started"));
        }
        self.0.platform.get().ok_or(CoreError::Unexpected("no platform"))
    }

    pub(crate) async fn forget_google(&self, platform: &Platform) {
        if let Err(error) = platform.identity.forget().await {
            tracing::warn!(%error, "Google may not ask again which account to use");
        }
    }

    /// For steps that must not stop the ones after them.
    pub(crate) fn log(&self, what: &str, result: Result<(), impl std::fmt::Display>) -> bool {
        if let Err(error) = &result {
            tracing::error!(%error, "could not {what}");
        }
        result.is_ok()
    }

    /// Calls the API as the owner of `account`. A refused token is renewed once.
    pub(crate) async fn call<T: DeserializeOwned>(
        &self,
        account: &Arc<Account>,
        call: Call,
    ) -> Result<T, CoreError> {
        let result = self.try_call(account, &call).await;
        match &result {
            // Only a phone without a connection. After any other failure the delays of waiting posts count:
            // one route can fail for long while the others work.
            Err(CoreError::Offline { maybe_sent: false }) => self.0.offline.store(true, SeqCst),
            Err(CoreError::Offline { .. }) => {}
            Err(error) if error.names("account", "deleting") => self.account_is_deleting(account).await,
            Err(CoreError::Unauthenticated) => {}
            _ => {
                if self.0.offline.swap(false, SeqCst) {
                    self.resume().await;
                }
            }
        }
        result
    }

    async fn try_call<T: DeserializeOwned>(
        &self,
        account: &Arc<Account>,
        call: &Call,
    ) -> Result<T, CoreError> {
        let http = self.http()?;
        let token = self.token(account, None).await?;
        let result = http.api(call, &token).await;
        if !matches!(&result, Err(e) if e.status() == Some(401)) {
            return result;
        }
        let token = self.token(account, Some(&token)).await?;
        let result = http.api(call, &token).await;
        if !matches!(&result, Err(e) if e.status() == Some(401)) {
            return result;
        }
        // The token is fresh, so the profile is missing or the account is being deleted.
        match self.ask_profile(http, account, &token).await {
            Err(error) if error.names("account", "deleting") => Err(error),
            _ => Err(CoreError::Unauthenticated),
        }
    }

    /// Call when the phone gets a connection or the app comes to the front. Waiting posts are tried now.
    pub async fn resume(&self) {
        if let Some(account) = self.account() {
            self.log("resume posts", account.try_posts_now().await);
        }
        self.0.wake.notify_one();
    }
}
