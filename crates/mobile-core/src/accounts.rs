//! Files of the accounts on this phone. At most one account is open.
//!
//! `account-<id>.db` holds an account's records. `social/<id>/` holds its drafts and saved pictures, and exists
//! while the account may have social data. `active-account` names the open account. `unfinished-task` names
//! work that must be completed if the app stops in the middle of it. `account-<id>.deletion-asked` exists while
//! the answer to a request to delete that account is unknown.

use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    sync::{Arc, Mutex as StdMutex, atomic::AtomicU64},
};

use fitness_contracts::PendingPost;
use serde::{Deserialize, Serialize};
use sqlx::SqliteConnection;
use tokio::sync::{Mutex, watch};
use uuid::Uuid;

use crate::{
    Clock, CoreError, MobileCore, Storage, copies, core::View, files, groups::Order, problems,
    runs::RunService,
};

const ACTIVE: &str = "active-account";
const TASK: &str = "unfinished-task";
/// The records from before sign-in existed.
const LOCAL_ACCOUNT: Uuid = Uuid::nil();

/// One open account.
pub struct Account {
    pub id: Uuid,
    pub storage: Storage,
    pub runs: RunService,
    folder: PathBuf,
    /// True while nobody may send posts of this account.
    pub(crate) stopped: watch::Sender<bool>,
    /// Changes when a post was cancelled, so that its file transfer ends.
    pub(crate) interrupted: watch::Sender<u64>,
    /// Held while one post is being sent.
    pub(crate) sending: Mutex<()>,
    /// Failed tries in a row, for the delay before the next one.
    pub(crate) failures: StdMutex<HashMap<Uuid, u32>>,
    /// Posts sent since the account was opened, so that a repeated tap gets the same answer.
    pub(crate) published: StdMutex<HashMap<Uuid, PendingPost>>,
    /// One's own posts that were seen since the account was opened.
    pub(crate) own_posts: StdMutex<HashSet<Uuid>>,
    /// The highest privacy and words revisions that the server has answered for something of one's own, by path.
    pub(crate) revisions: StdMutex<HashMap<String, (i32, i32)>>,
    /// Which answer about each group is the newest.
    pub(crate) groups: StdMutex<Order>,
    /// Held while the copy of the profile or of a group is compared and replaced.
    pub(crate) keeping: Mutex<()>,
    /// The paths of the privacy choices whose request is running or waits here.
    pub(crate) choices: StdMutex<Vec<String>>,
    /// Counts the choices that have noted their revision.
    pub(crate) noted: AtomicU64,
    /// Held while a privacy choice begins, and while it is found out how an earlier one has ended.
    pub(crate) settling: Mutex<()>,
}

/// How an account is closed, and which step an interrupted task has reached.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Step {
    /// The session ended by itself. Unsent posts stay for the same account.
    SessionEnded,
    SignOut,
    /// The server's answer to the request is not known yet. The session that sent it asks again.
    DeletionSent,
    /// The server deletes the account, so its records on this phone go too.
    DeletionAccepted,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Task {
    pub account: Uuid,
    pub step: Step,
}

impl Account {
    async fn open(dir: &Path, id: Uuid, clock: &Arc<dyn Clock>) -> Result<Self, CoreError> {
        let folder = social_folder(dir, id);
        create_folders(&folder)?;
        let storage = Storage::open(dir, id).await?;
        let runs = RunService::new(storage.clone(), clock.clone()).await?;
        let account = Self {
            id,
            storage,
            runs,
            folder,
            stopped: watch::Sender::new(false),
            interrupted: watch::Sender::new(0),
            sending: Mutex::new(()),
            failures: StdMutex::default(),
            published: StdMutex::default(),
            own_posts: StdMutex::default(),
            revisions: StdMutex::default(),
            groups: StdMutex::default(),
            keeping: Mutex::default(),
            choices: StdMutex::default(),
            noted: AtomicU64::default(),
            settling: Mutex::new(()),
        };
        account.prepare_posts().await?;
        // Not a reason to keep the fitness records closed. Before a copy is shown, this happens again.
        if let Err(error) = copies::delete_expired(&account, &**clock).await {
            tracing::error!(%error, "could not delete old copies");
        }
        Ok(account)
    }

    pub(crate) fn draft_file(&self, id: Uuid) -> PathBuf {
        self.folder.join("drafts").join(draft_name(id))
    }

    pub(crate) fn pictures(&self) -> PathBuf {
        self.folder.join("pictures")
    }

    /// Deletes the saved pictures whose name starts like this.
    pub(crate) fn delete_pictures(&self, prefix: &str) -> Result<(), CoreError> {
        for file in files::list(&self.pictures())? {
            if file.file_name().to_string_lossy().starts_with(prefix) {
                files::remove(&file.path())?;
            }
        }
        Ok(())
    }

    /// Opening the app is a reason to try waiting posts at once, except where the server asked to wait. Drafts
    /// that were never published cannot be found again, so they are deleted.
    async fn prepare_posts(&self) -> Result<(), CoreError> {
        sqlx::query("UPDATE pending_uploads SET state = 'WAITING' WHERE state = 'UPLOADING'")
            .execute(self.storage.writer())
            .await?;
        self.try_posts_now().await?;
        let mut named: Vec<String> = sqlx::query_scalar("SELECT local_file FROM pending_uploads")
            .fetch_all(self.storage.writer())
            .await?;
        let drafts = self.folder.join("drafts");
        // The picture of a settled post goes just before its row. Here the app stopped between the two.
        let is_missing = |name: &mut String| drafts.join(name).try_exists().is_ok_and(|exists| !exists);
        for name in named.extract_if(.., is_missing) {
            sqlx::query("DELETE FROM pending_uploads WHERE local_file = ?1")
                .bind(name)
                .execute(self.storage.writer())
                .await?;
        }
        for file in files::list(&drafts)? {
            if !named.iter().any(|name| file.file_name() == name.as_str()) {
                files::remove(&file.path())?;
            }
        }
        Ok(())
    }

    pub(crate) async fn try_posts_now(&self) -> Result<(), CoreError> {
        sqlx::query(
            "UPDATE pending_uploads SET next_attempt_ms = NULL
             WHERE state = 'WAITING' AND last_error_key IS NOT 'error.rateLimited'",
        )
        .execute(self.storage.writer())
        .await?;
        Ok(())
    }

    /// Deletes what others shared and, unless `keep_posts`, what the person has not sent yet.
    async fn wipe_social(&self, keep_posts: bool) -> Result<(), CoreError> {
        if keep_posts {
            let mut tx = self.storage.writer().begin().await?;
            delete_copies(&mut tx).await?;
            tx.commit().await?;
            self.delete_pictures("")?;
        } else {
            wipe_social(&self.storage, &self.folder).await?;
        }
        Ok(())
    }
}

fn create_folders(folder: &Path) -> Result<(), CoreError> {
    std::fs::create_dir_all(folder.join("drafts"))?;
    Ok(std::fs::create_dir_all(folder.join("pictures"))?)
}

pub fn draft_name(id: Uuid) -> String {
    format!("{id}.jpg")
}

fn social_folder(dir: &Path, id: Uuid) -> PathBuf {
    dir.join("social").join(id.to_string())
}

async fn delete_copies(tx: &mut SqliteConnection) -> Result<(), CoreError> {
    sqlx::query("DELETE FROM social_cache").execute(&mut *tx).await?;
    sqlx::query("DELETE FROM own_posts").execute(&mut *tx).await?;
    sqlx::query("DELETE FROM saved_pictures").execute(tx).await?;
    Ok(())
}

async fn wipe_social(storage: &Storage, folder: &Path) -> Result<(), CoreError> {
    let mut tx = storage.writer().begin().await?;
    sqlx::query("DELETE FROM pending_uploads").execute(&mut *tx).await?;
    delete_copies(&mut tx).await?;
    tx.commit().await?;
    storage.empty_journal().await;
    Ok(files::remove_folder(folder)?)
}

/// Deletes unsent posts and social copies of every account but `keep`.
async fn wipe_others(dir: &Path, keep: Uuid) -> Result<(), CoreError> {
    for entry in files::list(&dir.join("social"))? {
        let id = entry.file_name().to_str().and_then(|name| Uuid::parse_str(name).ok());
        let Some(id) = id.filter(|id| *id != keep) else { continue };
        wipe_closed(dir, id).await?;
    }
    Ok(())
}

/// Records that cannot be opened must not keep other people out. In that case only the files are deleted, and an
/// empty folder stays, so that the next sign-in tries again.
async fn wipe_closed(dir: &Path, id: Uuid) -> Result<(), CoreError> {
    let folder = social_folder(dir, id);
    if !Storage::file(dir, id).exists() {
        return Ok(files::remove_folder(&folder)?);
    }
    let wiped = async {
        let storage = Storage::open(dir, id).await?;
        let result = wipe_social(&storage, &folder).await;
        storage.close().await;
        result
    };
    if let Err(error) = wiped.await {
        tracing::error!(%error, "unsent posts stay in records that cannot be opened");
        files::remove_folder(&folder)?;
        std::fs::create_dir_all(&folder)?;
    }
    Ok(())
}

pub fn erase_records(dir: &Path, id: Uuid) -> Result<(), CoreError> {
    files::remove_folder(&social_folder(dir, id))?;
    problems::erase(dir)?;
    let file = Storage::file(dir, id);
    // The question goes last. Until then, this can be repeated.
    for part in [beside(&file, "-wal"), beside(&file, "-shm"), file, question(dir, id)] {
        files::remove(&part)?;
    }
    Ok(files::sync_folder(&Storage::file(dir, id))?)
}

fn beside(file: &Path, suffix: &str) -> PathBuf {
    let mut name = file.as_os_str().to_owned();
    name.push(suffix);
    name.into()
}

/// Gives the records from before sign-in to the first account on this phone. The rename of the main file
/// decides: before it, a repeated call starts again, and after it there is nothing left to move.
async fn adopt_local_records(dir: &Path, id: Uuid) -> Result<(), CoreError> {
    let (from, to) = (Storage::file(dir, LOCAL_ACCOUNT), Storage::file(dir, id));
    if !from.exists() || has_account_records(dir)? {
        return Ok(());
    }
    let storage = Storage::open(dir, LOCAL_ACCOUNT).await?;
    let complete = storage.checkpoint().await;
    storage.close().await;
    complete?;
    for suffix in ["-wal", "-shm"] {
        // What an earlier try left behind belongs to no database.
        files::remove(&beside(&to, suffix))?;
        let part = beside(&from, suffix);
        if part.exists() {
            std::fs::rename(&part, beside(&to, suffix))?;
        }
    }
    std::fs::rename(&from, &to)?;
    Ok(files::sync_folder(&to)?)
}

fn has_account_records(dir: &Path) -> Result<bool, CoreError> {
    Ok(files::list(dir)?.iter().any(|entry| {
        let name = entry.file_name();
        let id = name.to_str().and_then(|n| n.strip_prefix("account-")?.strip_suffix(".db"));
        id.and_then(|id| Uuid::parse_str(id).ok()).is_some_and(|id| id != LOCAL_ACCOUNT)
    }))
}

pub fn read_task(dir: &Path) -> Option<Task> {
    serde_json::from_slice(&files::read(&dir.join(TASK)).ok()??).ok()
}

pub fn write_task(dir: &Path, account: Uuid, step: Step) -> Result<(), CoreError> {
    let text = serde_json::to_vec(&Task { account, step }).map_err(|_| CoreError::Corrupt("task"))?;
    Ok(files::write_whole(&dir.join(TASK), &text)?)
}

pub fn clear_task(dir: &Path) -> Result<(), CoreError> {
    let file = dir.join(TASK);
    files::remove(&file)?;
    Ok(files::sync_folder(&file)?)
}

fn question(dir: &Path, id: Uuid) -> PathBuf {
    dir.join(format!("account-{id}.deletion-asked"))
}

/// True while the server may have accepted a request from this phone to delete the account. Unlike the task, this
/// outlives the session, so that a later sign-in can still settle it.
pub fn deletion_asked(dir: &Path, id: Uuid) -> bool {
    question(dir, id).exists()
}

/// True if the present session sent the request, so that it asks again.
pub fn is_unanswered(dir: &Path, id: Uuid) -> bool {
    read_task(dir).is_some_and(|task| task.account == id && task.step == Step::DeletionSent)
}

/// Call before the request is sent.
pub fn ask_deletion(dir: &Path, id: Uuid) -> Result<(), CoreError> {
    write_task(dir, id, Step::DeletionSent)?;
    Ok(files::write_whole(&question(dir, id), b"")?)
}

pub fn deletion_refused(dir: &Path, id: Uuid) -> Result<(), CoreError> {
    files::remove(&question(dir, id))?;
    clear_task(dir)
}

/// The server knows of no deletion, so a request from an earlier session did not arrive. One from the present
/// session can still be on its way.
pub fn not_deleting(dir: &Path, id: Uuid) -> Result<(), CoreError> {
    if !deletion_asked(dir, id) || is_unanswered(dir, id) {
        return Ok(());
    }
    Ok(files::remove(&question(dir, id))?)
}

pub fn forget_active(dir: &Path) -> Result<(), CoreError> {
    Ok(files::remove(&dir.join(ACTIVE))?)
}

/// Finishes cleaning that was interrupted, then opens the account named by `active-account`.
pub async fn open_last(dir: &Path, clock: &Arc<dyn Clock>) -> Result<Option<Arc<Account>>, CoreError> {
    match read_task(dir) {
        Some(Task { account, step: Step::SignOut }) => {
            wipe_closed(dir, account).await?;
            forget_active(dir)?;
        }
        Some(Task { account, step: Step::DeletionAccepted }) => {
            erase_records(dir, account)?;
            forget_active(dir)?;
        }
        _ => {}
    }
    let active = files::read(&dir.join(ACTIVE))?;
    let id = active.and_then(|text| Uuid::parse_str(std::str::from_utf8(&text).ok()?.trim()).ok());
    match id {
        Some(id) => Ok(Some(Arc::new(Account::open(dir, id, clock).await?))),
        None => Ok(None),
    }
}

impl MobileCore {
    /// Opens the account of the person who has just signed in. The caller holds the gate.
    pub(crate) async fn open_account(&self, id: Uuid) -> Result<Arc<Account>, CoreError> {
        let dir = &self.0.dir;
        if let Some(open) = self.account() {
            if open.id == id {
                // A run kept it open after the session ended.
                create_folders(&open.folder)?;
                open.runs.unseal().await;
                open.stopped.send_replace(false);
                return Ok(open);
            }
            open.runs.seal().await?;
            self.close(&open, Step::SignOut).await;
        }
        wipe_others(dir, id).await?;
        adopt_local_records(dir, id).await?;
        let account = Arc::new(Account::open(dir, id, &self.0.clock).await?);
        files::write_whole(&dir.join(ACTIVE), id.to_string().as_bytes())?;
        self.set_account(Some(account.clone()));
        Ok(account)
    }

    /// Closes an account whose session is gone. The caller holds the gate. With an unfinished run, the
    /// records stay open and the rest happens when the run ends. Returns true when everything is done.
    pub(crate) async fn close(&self, account: &Arc<Account>, step: Step) -> bool {
        account.stopped.send_replace(true);
        self.transfer_cancel();
        let sending = account.sending.lock().await;
        crate::core::locked(&self.0.comments).clear();
        crate::core::locked(&self.0.new_ids).clear();
        let wiped = account.wipe_social(step == Step::SessionEnded).await;
        drop(sending);
        let mut done = self.log("delete social data", wiped);
        if account.runs.seal().await.is_err() {
            self.close_after_run(account, step);
            return false;
        }
        self.set_account(None);
        done &= self.log("close the account", forget_active(&self.0.dir));
        account.storage.close().await;
        if step == Step::DeletionAccepted {
            done &= self.log("delete the records", erase_records(&self.0.dir, account.id));
        }
        if let Some(platform) = self.0.platform.get() {
            platform.observer.account_closed(account.id).await;
        }
        done
    }

    fn close_after_run(&self, account: &Arc<Account>, step: Step) {
        let (core, account) = (self.clone(), account.clone());
        tokio::spawn(async move {
            let mut progress = account.runs.subscribe();
            while account.runs.current().await.is_some() {
                if progress.changed().await.is_err() {
                    return;
                }
            }
            let _gate = core.0.gate.lock().await;
            let still_open = core.account().is_some_and(|open| Arc::ptr_eq(&open, &account));
            if still_open && core.view() == View::Out && core.close(&account, step).await {
                core.log("clear the task", clear_task(&core.0.dir));
            }
        });
    }
}
