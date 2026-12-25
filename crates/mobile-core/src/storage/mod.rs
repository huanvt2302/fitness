//! The only code that opens the local database. One connection writes; a small pool reads.

mod activities;

use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use sqlx::{
    SqlitePool,
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions},
};
use tokio::sync::Mutex;
use uuid::Uuid;

use crate::CoreError;

pub(crate) use activities::{
    complete_activity, find_activity, insert_activity, parse_id, update_imported_activity,
};

static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!("./migrations");

/// Each account has its own file, so one account's records are never open for another.
#[derive(Debug, Clone)]
pub struct Storage {
    writer: SqlitePool,
    reader: SqlitePool,
    /// Held during an import, so there is one at a time.
    importing: Arc<Mutex<()>>,
}

impl Storage {
    pub async fn open(dir: &Path, account: Uuid) -> Result<Self, CoreError> {
        Self::open_with_key(dir, account, None).await
    }

    #[must_use]
    pub(crate) fn file(dir: &Path, account: Uuid) -> PathBuf {
        dir.join(format!("account-{account}.db"))
    }

    /// The key has an effect only when built with SQLCipher.
    pub async fn open_with_key(dir: &Path, account: Uuid, key: Option<&str>) -> Result<Self, CoreError> {
        std::fs::create_dir_all(dir)?;
        let mut options = SqliteConnectOptions::new();
        if let Some(key) = key {
            // Must be the first statement on a connection.
            options = options.pragma("key", format!("'{}'", key.replace('\'', "''")));
        }
        let options = options
            .filename(Self::file(dir, account))
            .create_if_missing(true)
            .foreign_keys(true)
            .journal_mode(SqliteJournalMode::Wal)
            // Deleted captions and routes are overwritten instead of only being marked as free.
            .pragma("secure_delete", "ON")
            .busy_timeout(Duration::from_secs(5));
        let writer = SqlitePoolOptions::new()
            .max_connections(1)
            .idle_timeout(None)
            .max_lifetime(None)
            .connect_with(options.clone())
            .await?;
        MIGRATOR.run(&writer).await?;
        let reader =
            SqlitePoolOptions::new().max_connections(3).connect_with(options.read_only(true)).await?;
        Ok(Self { writer, reader, importing: Arc::default() })
    }

    #[must_use]
    pub fn writer(&self) -> &SqlitePool {
        &self.writer
    }

    pub(crate) fn importing(&self) -> &Mutex<()> {
        &self.importing
    }

    #[must_use]
    pub fn reader(&self) -> &SqlitePool {
        &self.reader
    }

    pub async fn schema_version(&self) -> Result<i64, CoreError> {
        Ok(sqlx::query_scalar("SELECT COALESCE(MAX(version), 0) FROM _sqlx_migrations")
            .fetch_one(&self.reader)
            .await?)
    }

    /// Moves everything from the journal into the main file and empties the journal.
    pub(crate) async fn checkpoint(&self) -> Result<(), CoreError> {
        let (busy, _, _): (i64, i64, i64) =
            sqlx::query_as("PRAGMA wal_checkpoint(TRUNCATE)").fetch_one(&self.writer).await?;
        if busy == 0 { Ok(()) } else { Err(CoreError::Conflict("the database is in use")) }
    }

    /// Old text also has to leave the journal. Another reader can delay this until the database is closed.
    pub(crate) async fn empty_journal(&self) {
        if let Err(error) = self.checkpoint().await {
            tracing::warn!(%error, "the journal is emptied later");
        }
    }

    pub async fn close(&self) {
        self.reader.close().await;
        self.writer.close().await;
    }
}
