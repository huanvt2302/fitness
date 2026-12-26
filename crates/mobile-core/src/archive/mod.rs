//! One file with all records of a person, to keep and to restore. Rust writes and reads plain files in a
//! private folder; Android packs and unpacks them.

mod check;
mod coach;
mod collect;
mod format;
mod gpx;
mod personal;
mod read;
mod restore;
mod social;
mod write;

use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering::SeqCst},
    },
};

use fitness_contracts::{DataCounts, ExportPrepareRequest, ExportReady, ImportPreview, SocialPart};
use sqlx::SqliteConnection;
use uuid::Uuid;

use crate::{Account, CoreError, MobileCore, Now, core::locked, data, files};
use format::{FORMAT, Manifest};
pub use read::{MAX_ENTRIES, MAX_ENTRY_BYTES, MAX_TOTAL_BYTES, Unpacked};

const FOLDER: &str = "transfer";

/// One prepared export or one unpacked import at a time.
#[derive(Default)]
pub(crate) struct Transfers {
    /// Set while something is at work. True asks it to stop.
    stop: Option<Arc<AtomicBool>>,
    prepared: Option<Prepared>,
}

enum Prepared {
    Export { account: Uuid, name: String },
    Import { account: Uuid, files: Vec<Unpacked> },
}

/// Work on the private folder. While it exists, no other can begin.
pub struct Transfer {
    core: MobileCore,
    stop: Arc<AtomicBool>,
    /// The folder is still needed when this ends.
    keep: bool,
}

impl Transfer {
    fn stopped(&self) -> Result<(), CoreError> {
        if self.stop.load(SeqCst) { Err(CoreError::Transfer("gone")) } else { Ok(()) }
    }

    fn keep(mut self, prepared: Prepared) {
        locked(&self.core.0.transfers).prepared = Some(prepared);
        self.keep = true;
    }
}

impl Drop for Transfer {
    fn drop(&mut self) {
        let mut transfers = locked(&self.core.0.transfers);
        transfers.stop = None;
        if !self.keep || self.stop.load(SeqCst) {
            transfers.prepared = None;
            self.core.log("empty the transfer folder", empty_folder(&self.core.0.dir));
        }
    }
}

pub(crate) fn empty_folder(dir: &Path) -> Result<(), CoreError> {
    Ok(files::remove_folder(&dir.join(FOLDER))?)
}

/// All files below a folder, with their names inside the ZIP.
fn contents(folder: &Path, prefix: &str, found: &mut Vec<Unpacked>) -> Result<(), CoreError> {
    for entry in files::list(folder)? {
        let name = format!("{prefix}{}", entry.file_name().to_string_lossy());
        let data = entry.metadata()?;
        if data.is_dir() {
            contents(&entry.path(), &format!("{name}/"), found)?;
        } else {
            found.push(Unpacked { name, path: entry.path(), bytes: data.len() });
        }
    }
    Ok(())
}

fn route_name(run: Uuid) -> String {
    format!("fitness/routes/{run}.gpx")
}

fn photo_name(photo: Uuid) -> String {
    format!("fitness/photos/{photo}.jpg")
}

async fn built_in(connection: &mut SqliteConnection) -> Result<HashSet<Uuid>, CoreError> {
    let ids: Vec<String> =
        sqlx::query_scalar("SELECT id FROM exercises WHERE is_custom = 0").fetch_all(connection).await?;
    ids.iter().map(|id| crate::text::id(id)).collect()
}

/// A full phone gets its own text.
fn full(error: CoreError) -> CoreError {
    match error {
        CoreError::File(error)
            if matches!(
                error.kind(),
                std::io::ErrorKind::StorageFull | std::io::ErrorKind::QuotaExceeded
            ) =>
        {
            CoreError::Transfer("full")
        }
        error => error,
    }
}

impl MobileCore {
    fn begin_transfer(&self, keep: bool) -> Result<Transfer, CoreError> {
        let mut transfers = locked(&self.0.transfers);
        if transfers.stop.is_some() {
            return Err(CoreError::Transfer("busy"));
        }
        let stop = Arc::new(AtomicBool::new(false));
        transfers.stop = Some(stop.clone());
        Ok(Transfer { core: self.clone(), stop, keep })
    }

    /// An empty folder, after the last prepared transfer is gone.
    fn new_folder(&self) -> Result<PathBuf, CoreError> {
        locked(&self.0.transfers).prepared = None;
        empty_folder(&self.0.dir)?;
        let folder = self.0.dir.join(FOLDER);
        std::fs::create_dir_all(&folder)?;
        Ok(folder)
    }

    pub async fn export_prepare(
        &self,
        now: &Now,
        app_version: &str,
        request: ExportPrepareRequest,
    ) -> Result<ExportReady, CoreError> {
        let account = self.signed_in().await?;
        let work = self.begin_transfer(false)?;
        self.export(&account, now, app_version, request.with_social, work).await.map_err(full)
    }

    async fn export(
        &self,
        account: &Arc<Account>,
        now: &Now,
        app_version: &str,
        with_social: bool,
        work: Transfer,
    ) -> Result<ExportReady, CoreError> {
        let folder = self.new_folder()?;
        std::fs::create_dir_all(folder.join("fitness/routes"))?;
        std::fs::create_dir_all(folder.join("fitness/photos"))?;
        let mut tx = account.storage.reader().begin().await?;
        let collected = collect::collect(&mut tx).await?;
        let mut archive = collected.archive;
        let built_in = built_in(&mut tx).await?;
        let points = write::routes(&mut tx, &folder, &archive.activities, || work.stopped()).await?;
        write::photos(&mut tx, &folder, &mut archive.activities, || work.stopped()).await?;
        let open_left_out = data::has_open_activity(&mut tx).await?;
        drop(tx);
        let left_out = collected.damaged + check::repair(&mut archive, &points, &built_in);
        let runs = archive.activities.iter().filter(|a| a.has_route()).map(|a| route_name(a.id));
        let photos = archive.activities.iter().filter_map(|a| Some(photo_name(a.photo.as_ref()?.id)));
        let kept: HashSet<String> = runs.chain(photos).collect();
        for part in ["fitness/routes", "fitness/photos"] {
            for entry in files::list(&folder.join(part))? {
                if !kept.contains(&format!("{part}/{}", entry.file_name().to_string_lossy())) {
                    files::remove(&entry.path())?;
                }
            }
        }

        let (social, posts) = if with_social {
            social::write(self, account, &folder, &work).await?
        } else {
            (SocialPart::LeftOut, 0)
        };
        let manifest = Manifest {
            format: FORMAT.into(),
            format_version: archive.version(),
            app_version: app_version.to_owned(),
            created_at_ms: now.wall_ms,
            account_id: account.id,
            social: social == SocialPart::Included,
        };
        write::fitness(&folder, &manifest, &archive, &collected.exercise_names)?;
        let mut entries = Vec::new();
        contents(&folder, "", &mut entries)?;
        read::check_size(&entries)?;
        // The same check as when restoring. A fault here is a mistake in this app, and the file would be useless.
        let read = read::read(&entries, &built_in).map_err(|_| CoreError::Corrupt("export"))?;
        if read.archive != archive {
            return Err(CoreError::Corrupt("export"));
        }
        work.stopped()?;
        let name = format!("fitnesscircle-{}.zip", now.today());
        work.keep(Prepared::Export { account: account.id, name });
        Ok(ExportReady {
            counts: archive.counts(),
            social,
            posts,
            bytes: i64::try_from(entries.iter().map(|entry| entry.bytes).sum::<u64>()).unwrap_or(i64::MAX),
            open_left_out,
            left_out,
        })
    }

    /// The folder to pack and the suggested file name. Hold the first value until the file is saved or not.
    pub async fn export_ready(&self) -> Result<(Transfer, PathBuf, String), CoreError> {
        let account = self.signed_in().await?;
        let work = self.begin_transfer(true)?;
        let name = match &locked(&self.0.transfers).prepared {
            Some(Prepared::Export { account: owner, name }) if *owner == account.id => name.clone(),
            _ => return Err(CoreError::Transfer("gone")),
        };
        Ok((work, self.0.dir.join(FOLDER), name))
    }

    /// Only after the whole file was written and read again.
    pub async fn export_saved(&self, now: &Now, mut work: Transfer) -> Result<(), CoreError> {
        work.keep = false;
        let account = self.signed_in().await?;
        sqlx::query("INSERT OR REPLACE INTO data_exports (id, saved_at_ms) VALUES (1, ?1)")
            .bind(now.wall_ms)
            .execute(account.storage.writer())
            .await?;
        Ok(())
    }

    /// An empty folder for the files of a ZIP.
    pub async fn import_folder(&self) -> Result<(Transfer, PathBuf), CoreError> {
        self.signed_in().await?;
        let work = self.begin_transfer(false)?;
        let folder = self.new_folder().map_err(full)?;
        Ok((work, folder))
    }

    /// Checks everything and says what a restore would add. Nothing is changed.
    pub async fn import_read(
        &self,
        now: &Now,
        work: Transfer,
        files: Vec<Unpacked>,
    ) -> Result<ImportPreview, CoreError> {
        let account = self.signed_in().await?;
        let mut tx = account.storage.writer().begin().await?;
        let content = read::read(&files, &built_in(&mut tx).await?)?;
        work.stopped()?;
        let to_add = restore::restore(&mut tx, now, &content, false).await;
        tx.rollback().await?;
        let to_add = to_add?;
        work.stopped()?;
        let manifest = content.manifest;
        let preview = ImportPreview {
            created_at_ms: manifest.created_at_ms,
            app_version: manifest.app_version.chars().filter(|c| !c.is_control()).take(40).collect(),
            same_account: manifest.account_id == account.id,
            in_file: content.archive.counts(),
            to_add,
        };
        work.keep(Prepared::Import { account: account.id, files });
        Ok(preview)
    }

    /// Adds the records of the file that [`Self::import_read`] has checked. After an error nothing was added,
    /// and it can be tried again.
    pub async fn import_apply(&self, now: &Now) -> Result<DataCounts, CoreError> {
        let account = self.signed_in().await?;
        let mut work = self.begin_transfer(true)?;
        let files = match &locked(&self.0.transfers).prepared {
            Some(Prepared::Import { account: owner, files }) if *owner == account.id => files.clone(),
            _ => return Err(CoreError::Transfer("gone")),
        };
        let mut tx = account.storage.writer().begin().await?;
        if data::has_open_activity(&mut tx).await? {
            return Err(crate::workouts::ACTIVITY_OPEN);
        }
        let content = read::read(&files, &built_in(&mut tx).await?)?;
        let added = restore::restore(&mut tx, now, &content, true).await?;
        tx.commit().await?;
        work.keep = false;
        account.storage.empty_journal().await;
        Ok(added)
    }

    /// Does not wait. Running work stops at its next step and empties the folder itself.
    pub fn transfer_cancel(&self) {
        let mut transfers = locked(&self.0.transfers);
        if let Some(stop) = &transfers.stop {
            stop.store(true, SeqCst);
        } else {
            transfers.prepared = None;
            self.log("empty the transfer folder", empty_folder(&self.0.dir));
        }
    }
}
