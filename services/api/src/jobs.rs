//! Work after a commit: stored files, expired rows and account erasure.

use std::{
    fs::OpenOptions,
    io::{BufRead, BufReader, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};

use sqlx::{Connection, PgConnection, PgPool};
use thiserror::Error;
use uuid::Uuid;

use crate::{
    account::{is_being_deleted, lock_person, mark_deleted, remove_content},
    auth::AuthAdmin,
    error::ApiError,
    groups::delete_group,
    media::{forget_upload, upload_key},
    store::Store,
};

const EVERY: Duration = Duration::from_secs(30);
const FIRST_RETRY_SECONDS: i64 = 60;
/// Every job here erases something personal, so it is tried again without end, at least once a day.
const LAST_RETRY_SECONDS: i64 = 24 * 60 * 60;
const WAIT_FOR_SETTINGS_SECONDS: i64 = 5 * 60;
/// Longer than any token lives, so that an old one cannot create the profile again.
const KEEP_PROFILE_SECONDS: i64 = 24 * 60 * 60;
/// A phone that did not hear that its deletion was accepted can still sign in and learn it.
const KEEP_SIGN_IN_SECONDS: i64 = 60 * 60;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Job {
    /// Removes files, media rows, comments, reactions and the caption, and keeps the empty post row.
    ErasePost(Uuid),
    /// The same for every deleted post of a person.
    EraseContent(Uuid),
    /// Only for the deletion log: the comment is gone already, or [`sweep`] erases it later.
    EraseComment(Uuid),
    /// Only for the deletion log: the group is gone already.
    EraseGroup(Uuid),
    /// Deletes one stored file. With `only_if_unused`, only when no row names it.
    DeleteObject { key: String, only_if_unused: bool },
    /// Files and content first, then the sign-in user after an hour, then the profile after a day.
    EraseAccount(Uuid),
}

/// Call it inside the transaction that makes the work necessary.
pub async fn enqueue(db: &mut PgConnection, job: &Job, delay: Duration) -> Result<(), ApiError> {
    let (kind, payload) = match job {
        Job::ErasePost(id) => ("ERASE_POST", serde_json::json!({ "id": id })),
        Job::EraseContent(id) => ("ERASE_CONTENT", serde_json::json!({ "id": id })),
        Job::EraseComment(id) => ("ERASE_COMMENT", serde_json::json!({ "id": id })),
        Job::EraseGroup(id) => ("ERASE_GROUP", serde_json::json!({ "id": id })),
        Job::DeleteObject { key, only_if_unused } => {
            ("DELETE_OBJECT", serde_json::json!({ "key": key, "onlyIfUnused": only_if_unused }))
        }
        Job::EraseAccount(id) => ("ERASE_ACCOUNT", serde_json::json!({ "id": id })),
    };
    let seconds = i64::try_from(delay.as_secs()).unwrap_or(i64::MAX);
    sqlx::query(
        "INSERT INTO jobs (kind, payload, run_after)
         VALUES ($1, $2::text::jsonb, now() + $3 * interval '1 second')",
    )
    .bind(kind)
    .bind(payload.to_string())
    .bind(seconds)
    .execute(db)
    .await?;
    Ok(())
}

#[derive(Debug, Error)]
pub enum JobError {
    #[error(transparent)]
    Api(#[from] ApiError),
    #[error("database: {0}")]
    Database(#[from] sqlx::Error),
    #[error("{0}")]
    SignIn(String),
    #[error("deletion log: {0}")]
    Log(#[from] std::io::Error),
    #[error("the job has an unknown form")]
    Unknown,
    #[error("a file arrived during the erasure")]
    FilesLeft,
}

enum Outcome {
    Done,
    /// Files and texts are gone. The sign-in user follows after so many seconds.
    ContentErased(i64),
    /// The sign-in user is gone. The profile follows later.
    SignInErased,
    /// Settings are missing. This is not a failure of the job.
    Waiting,
}

/// Runs in the API process. Several may run at once without doing the same work twice.
pub struct Worker {
    db: PgPool,
    store: Option<Store>,
    admin: Option<AuthAdmin>,
    deletion_log: Option<PathBuf>,
    warned_storage: AtomicBool,
    warned_admin: AtomicBool,
}

impl Worker {
    #[must_use]
    pub fn new(
        db: PgPool,
        store: Option<Store>,
        admin: Option<AuthAdmin>,
        deletion_log: Option<PathBuf>,
    ) -> Self {
        let warned = || AtomicBool::new(false);
        Self { db, store, admin, deletion_log, warned_storage: warned(), warned_admin: warned() }
    }

    pub async fn run(self) {
        let mut timer = tokio::time::interval(EVERY);
        timer.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            timer.tick().await;
            self.tick().await;
        }
    }

    /// One round. A failing part does not keep the others from running.
    pub async fn tick(&self) {
        self.log().await;
        if let Err(error) = sweep(&self.db).await {
            tracing::error!(%error, "expired rows were not removed");
        }
        if let Err(error) = self.run_due().await {
            tracing::error!(%error, "jobs could not be read");
        }
    }

    async fn log(&self) {
        if let Err(error) = self.log_deletions().await {
            tracing::error!(%error, "deletions could not be logged, so their erasure waits");
        }
    }

    async fn run_due(&self) -> Result<(), JobError> {
        let mut skipped = Vec::new();
        while self.run_next(&mut skipped).await? {
            // A round can be long, and accepted deletions must not wait for its end to be logged.
            self.log().await;
        }
        Ok(())
    }

    /// Runs one due job and holds its row meanwhile. False when nothing is due. When a service fails, the
    /// kinds of jobs that need it are `skipped` for this round, because each may wait 30 seconds for it.
    async fn run_next(&self, skipped: &mut Vec<&'static str>) -> Result<bool, JobError> {
        let mut tx = self.db.begin().await?;
        let row: Option<(i64, String, String, i16, i64)> = sqlx::query_as(
            "SELECT id, kind, payload::text, attempts, floor(extract(epoch FROM now() - created_at))::bigint
             FROM jobs
             WHERE run_after <= now() AND ($2 OR kind = 'DELETE_OBJECT' OR payload ? 'logged')
               AND kind <> ALL($1)
             ORDER BY run_after, id LIMIT 1 FOR UPDATE SKIP LOCKED",
        )
        .bind(&*skipped)
        .bind(self.deletion_log.is_none())
        .fetch_optional(&mut *tx)
        .await?;
        let Some((id, kind, payload, attempts, age)) = row else { return Ok(false) };
        // Apart from the row's own transaction, so that a failure can still be noted there.
        let mut work = tx.begin().await?;
        let result = self.perform(&mut work, &kind, &payload, age).await;
        match &result {
            Ok(_) => work.commit().await?,
            Err(_) => work.rollback().await?,
        }
        match result {
            Ok(Outcome::Done) => {
                sqlx::query("DELETE FROM jobs WHERE id = $1").bind(id).execute(&mut *tx).await?;
            }
            Ok(Outcome::ContentErased(wait)) => postpone(&mut tx, id, 0, wait, None).await?,
            Ok(Outcome::SignInErased) => {
                sqlx::query(
                    "UPDATE jobs SET payload = payload || '{\"signInErased\": true}', attempts = 0,
                       last_error = NULL, run_after = now() + $2 * interval '1 second' WHERE id = $1",
                )
                .bind(id)
                .bind(KEEP_PROFILE_SECONDS)
                .execute(&mut *tx)
                .await?;
            }
            Ok(Outcome::Waiting) => postpone(&mut tx, id, attempts, WAIT_FOR_SETTINGS_SECONDS, None).await?,
            Err(error) => {
                let attempts = attempts.saturating_add(1);
                tracing::error!(kind, attempts, %error, "a job failed and will be tried again");
                match error {
                    JobError::Api(ApiError::Storage(_)) => {
                        skipped.extend(["DELETE_OBJECT", "ERASE_ACCOUNT"]);
                    }
                    JobError::SignIn(_) => skipped.push("ERASE_ACCOUNT"),
                    _ => {}
                }
                postpone(&mut tx, id, attempts, retry_seconds(attempts), Some(error.to_string())).await?;
            }
        }
        tx.commit().await?;
        Ok(true)
    }

    /// `age` is the number of seconds since the job was made.
    async fn perform(
        &self,
        db: &mut PgConnection,
        kind: &str,
        payload: &str,
        age: i64,
    ) -> Result<Outcome, JobError> {
        let payload: serde_json::Value = serde_json::from_str(payload).map_err(|_| JobError::Unknown)?;
        let id = || payload["id"].as_str().and_then(|id| id.parse::<Uuid>().ok()).ok_or(JobError::Unknown);
        match kind {
            "ERASE_POST" => erase_posts(db, Some(id()?), None).await.map(|()| Outcome::Done),
            "ERASE_CONTENT" => erase_posts(db, None, Some(id()?)).await.map(|()| Outcome::Done),
            "ERASE_COMMENT" | "ERASE_GROUP" => Ok(Outcome::Done),
            "DELETE_OBJECT" => {
                let key = payload["key"].as_str().ok_or(JobError::Unknown)?;
                self.delete_object(db, key, payload["onlyIfUnused"] == true).await
            }
            "ERASE_ACCOUNT" => self.erase_account(id()?, payload["signInErased"] == true, age).await,
            _ => Err(JobError::Unknown),
        }
    }

    async fn delete_object(
        &self,
        db: &mut PgConnection,
        key: &str,
        only_if_unused: bool,
    ) -> Result<Outcome, JobError> {
        let Some(store) = self.storage() else { return Ok(Outcome::Waiting) };
        if only_if_unused && is_used(db, key).await? {
            return Ok(Outcome::Done);
        }
        store.delete(key).await?;
        Ok(Outcome::Done)
    }

    /// Starts from what still exists, so that it may stop anywhere and run again. Each step is saved at once.
    async fn erase_account(&self, person: Uuid, sign_in_erased: bool, age: i64) -> Result<Outcome, JobError> {
        if !self.erase_files(person).await? {
            return Ok(Outcome::Waiting);
        }
        let mut db = self.db.acquire().await?;
        erase_texts(&mut db, person).await?;
        if sign_in_erased {
            return erase_profile(&mut db, person).await.map(|()| Outcome::Done);
        }
        drop(db);
        if age < KEEP_SIGN_IN_SECONDS {
            return Ok(Outcome::ContentErased(KEEP_SIGN_IN_SECONDS - age));
        }
        let Some(admin) = &self.admin else {
            if !self.warned_admin.swap(true, Ordering::Relaxed) {
                tracing::warn!("accounts wait for erasure: AUTH_ADMIN_URL and AUTH_ADMIN_TOKEN are not set");
            }
            return Ok(Outcome::Waiting);
        };
        admin.delete_user(person).await.map_err(JobError::SignIn)?;
        Ok(Outcome::SignInErased)
    }

    /// Deletes each file before the row that names it. False when there are files but no storage.
    async fn erase_files(&self, person: Uuid) -> Result<bool, JobError> {
        let media: Vec<(Uuid, String)> =
            sqlx::query_as("SELECT id, object_key FROM post_media WHERE owner_id = $1")
                .bind(person)
                .fetch_all(&self.db)
                .await?;
        let avatar: Option<String> =
            sqlx::query_scalar("SELECT avatar_object_key FROM profiles WHERE id = $1")
                .bind(person)
                .fetch_optional(&self.db)
                .await?
                .flatten();
        if media.is_empty() && avatar.is_none() {
            return Ok(true);
        }
        let Some(store) = self.storage() else { return Ok(false) };
        for (id, key) in media {
            store.delete(&key).await?;
            store.delete(&upload_key(id)).await?;
            // An upload that finished in between has a new key, and its row stays for the next attempt.
            let mut tx = self.db.begin().await?;
            sqlx::query("DELETE FROM post_media WHERE id = $1 AND object_key = $2")
                .bind(id)
                .bind(&key)
                .execute(&mut *tx)
                .await?;
            if key == upload_key(id) {
                forget_upload(&mut tx, id).await?;
            }
            tx.commit().await?;
        }
        if let Some(key) = avatar {
            store.delete(&key).await?;
            sqlx::query("UPDATE profiles SET avatar_object_key = NULL, avatar_version = NULL WHERE id = $1")
                .bind(person)
                .execute(&self.db)
                .await?;
        }
        let left: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM post_media WHERE owner_id = $1)")
            .bind(person)
            .fetch_one(&self.db)
            .await?;
        if left { Err(JobError::FilesLeft) } else { Ok(true) }
    }

    fn storage(&self) -> Option<&Store> {
        if self.store.is_none() && !self.warned_storage.swap(true, Ordering::Relaxed) {
            tracing::warn!("stored files wait for deletion: no photo storage is configured");
        }
        self.store.as_ref()
    }

    /// Writes accepted deletions to the file before anything is erased. The commit that accepted them made the
    /// job row, so nothing is logged that did not happen. Without a file, jobs run unlogged.
    async fn log_deletions(&self) -> Result<(), JobError> {
        let Some(path) = self.deletion_log.clone() else { return Ok(()) };
        let mut tx = self.db.begin().await?;
        let rows: Vec<(i64, String, Option<String>, i64)> = sqlx::query_as(
            "SELECT id, kind, payload->>'id', (extract(epoch FROM created_at) * 1000000)::bigint FROM jobs
             WHERE kind <> 'DELETE_OBJECT' AND NOT payload ? 'logged' ORDER BY id FOR UPDATE SKIP LOCKED",
        )
        .fetch_all(&mut *tx)
        .await?;
        if rows.is_empty() {
            return Ok(());
        }
        let ids: Vec<i64> = rows.iter().map(|row| row.0).collect();
        let lines = rows
            .iter()
            .filter_map(|(_, kind, id, micros)| {
                let kind = kind.strip_prefix("ERASE_")?;
                Some(format!("{micros} {kind} {}\n", id.as_deref()?))
            })
            .collect::<String>();
        tokio::task::spawn_blocking(move || append(&path, &lines)).await.map_err(std::io::Error::other)??;
        sqlx::query("UPDATE jobs SET payload = payload || '{\"logged\": true}' WHERE id = ANY($1)")
            .bind(ids)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }
}

fn retry_seconds(attempts: i16) -> i64 {
    let doublings = u32::try_from(attempts.clamp(1, 20) - 1).unwrap_or(0);
    (FIRST_RETRY_SECONDS << doublings).min(LAST_RETRY_SECONDS)
}

async fn postpone(
    db: &mut PgConnection,
    id: i64,
    attempts: i16,
    seconds: i64,
    error: Option<String>,
) -> Result<(), JobError> {
    sqlx::query(
        "UPDATE jobs SET attempts = $2, run_after = now() + $3 * interval '1 second', last_error = $4
         WHERE id = $1",
    )
    .bind(id)
    .bind(attempts)
    .bind(seconds)
    .bind(error)
    .execute(db)
    .await?;
    Ok(())
}

async fn is_used(db: &mut PgConnection, key: &str) -> Result<bool, JobError> {
    Ok(sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM post_media WHERE object_key = $1)
             OR EXISTS (SELECT 1 FROM profiles WHERE avatar_object_key = $1)",
    )
    .bind(key)
    .fetch_one(db)
    .await?)
}

/// Empties one post or all of a person's posts, if they were deleted or removed. The files follow as jobs of
/// their own in the same transaction, so that none is forgotten.
async fn erase_posts(
    db: &mut PgConnection,
    post: Option<Uuid>,
    author: Option<Uuid>,
) -> Result<(), JobError> {
    let posts: Vec<Uuid> = sqlx::query_scalar(
        "SELECT id FROM posts WHERE (id = $1 OR author_id = $2)
           AND (deleted_at IS NOT NULL OR ($1 IS NOT NULL AND removed_by_moderation_at IS NOT NULL))
         ORDER BY id FOR UPDATE",
    )
    .bind(post)
    .bind(author)
    .fetch_all(&mut *db)
    .await?;
    for sql in [
        "WITH gone AS (DELETE FROM post_media WHERE post_id = ANY($1) RETURNING id, object_key)
         INSERT INTO jobs (kind, payload)
         SELECT DISTINCT 'DELETE_OBJECT', jsonb_build_object('key', key, 'onlyIfUnused', false)
         FROM gone, unnest(ARRAY[object_key, 'uploads/' || id]) AS key",
        "DELETE FROM comments WHERE post_id = ANY($1)",
        "DELETE FROM reactions WHERE post_id = ANY($1)",
        "DELETE FROM hidden_posts WHERE post_id = ANY($1)",
        "UPDATE posts SET caption = NULL, updated_at = now() WHERE id = ANY($1)",
    ] {
        sqlx::query(sql).bind(&posts).execute(&mut *db).await?;
    }
    Ok(())
}

/// Everything the person wrote. Friendships and the rest go with the profile.
async fn erase_texts(db: &mut PgConnection, person: Uuid) -> Result<(), JobError> {
    let mut tx = db.begin().await?;
    for sql in [
        "DELETE FROM comments WHERE author_id = $1",
        "DELETE FROM reactions WHERE user_id = $1",
        "DELETE FROM posts WHERE author_id = $1",
        "UPDATE content_reports SET details = NULL WHERE reporter_id = $1",
        "DELETE FROM friend_invites WHERE creator_id = $1",
        "UPDATE profiles SET display_name = '-', bio = NULL, preferred_activities = '{}' WHERE id = $1",
    ] {
        sqlx::query(sql).bind(person).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok(())
}

async fn erase_profile(db: &mut PgConnection, person: Uuid) -> Result<(), JobError> {
    sqlx::query("DELETE FROM profiles WHERE id = $1").bind(person).execute(db).await?;
    Ok(())
}

/// Removes what has reached the end of its time.
async fn sweep(db: &PgPool) -> Result<(), JobError> {
    let mut tx = db.begin().await?;
    // Pictures that were uploaded but never used.
    let unused: Vec<(Uuid, String)> = sqlx::query_as(
        "DELETE FROM post_media WHERE post_id IS NULL AND created_at < now() - interval '24 hours'
         RETURNING id, object_key",
    )
    .fetch_all(&mut *tx)
    .await?;
    for (id, key) in unused {
        enqueue(&mut tx, &Job::DeleteObject { key, only_if_unused: true }, Duration::ZERO).await?;
        // The phone may have asked for a new link a moment ago.
        forget_upload(&mut tx, id).await?;
    }
    for sql in [
        // Posts that were removed two weeks ago, and deleted posts whose job is missing.
        "INSERT INTO jobs (kind, payload)
         SELECT 'ERASE_POST', jsonb_build_object('id', p.id) FROM posts p
         WHERE (p.deleted_at IS NOT NULL OR p.removed_by_moderation_at < now() - interval '14 days')
           AND (p.caption IS NOT NULL OR EXISTS (SELECT 1 FROM post_media m WHERE m.post_id = p.id))
           AND NOT EXISTS (
             SELECT 1 FROM jobs j WHERE j.run_after <= now() + interval '1 day'
               AND ((j.kind = 'ERASE_POST' AND j.payload->>'id' = p.id::text)
                 OR (j.kind IN ('ERASE_CONTENT', 'ERASE_ACCOUNT') AND j.payload->>'id' = p.author_id::text)))",
        // The empty rows stay so long to refuse a phone that sends the same post again.
        "DELETE FROM posts p
         WHERE COALESCE(p.deleted_at, p.removed_by_moderation_at) < now() - interval '30 days'
           AND p.caption IS NULL AND NOT EXISTS (SELECT 1 FROM post_media m WHERE m.post_id = p.id)",
        // Kept as long as a removed post, so that the operator can look at them again.
        "DELETE FROM comments WHERE removed_by_moderation_at < now() - interval '14 days'",
        // Declined requests end together with pending ones, so that the sender sees no difference.
        "DELETE FROM friendships
         WHERE status IN ('PENDING', 'DECLINED') AND created_at < now() - interval '30 days'",
        "DELETE FROM friend_invites WHERE expires_at <= now()",
        // The same for invitations to groups.
        "DELETE FROM group_members WHERE status <> 'JOINED' AND created_at < now() - interval '30 days'",
        "DELETE FROM challenges WHERE end_date < (now() AT TIME ZONE 'UTC')::date - 30",
        "DELETE FROM group_events WHERE starts_at < now() - interval '30 days'",
        "DELETE FROM notifications WHERE created_at < now() - interval '90 days'",
        "DELETE FROM ai_usage WHERE day < (now() AT TIME ZONE 'UTC')::date - 60",
        "DELETE FROM content_reports WHERE status <> 'OPEN' AND resolved_at < now() - interval '1 year'",
    ] {
        sqlx::query(sql).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok(())
}

// The deletion log: one line for each deletion, with time in microseconds, kind and ID.

fn append(path: &Path, lines: &str) -> std::io::Result<()> {
    let mut file = OpenOptions::new().create(true).read(true).append(true).open(path)?;
    // A line that was cut short by a crash must not swallow the next one.
    if file.metadata()?.len() > 0 {
        let mut last = [0];
        file.seek(SeekFrom::End(-1))?;
        file.read_exact(&mut last)?;
        if last != *b"\n" {
            file.write_all(b"\n")?;
        }
    }
    file.write_all(lines.as_bytes())?;
    file.sync_data()
}

struct Deletion {
    micros: i64,
    kind: String,
    id: Uuid,
}

fn parse(line: &str) -> Option<Deletion> {
    let mut parts = line.split(' ');
    let (micros, kind, id) = (parts.next()?, parts.next()?, parts.next()?);
    let known = ["POST", "COMMENT", "CONTENT", "ACCOUNT", "GROUP"].contains(&kind) && parts.next().is_none();
    known.then_some(())?;
    Some(Deletion { micros: micros.parse().ok()?, kind: kind.to_owned(), id: id.parse().ok()? })
}

/// Repeats the logged deletions after a backup was restored. Repeating it again changes nothing. The worker
/// then erases the files. Answers how many lines were applied and how many could not be read.
pub async fn reapply_deletions(db: &PgPool, path: &Path) -> Result<(usize, usize), JobError> {
    let (mut applied, mut unreadable) = (0, 0);
    for line in BufReader::new(std::fs::File::open(path)?).split(b'\n') {
        let line = line?;
        if line.is_empty() {
            continue;
        }
        if let Some(deletion) = std::str::from_utf8(&line).ok().and_then(parse) {
            reapply(db, &deletion).await?;
            applied += 1;
        } else {
            unreadable += 1;
        }
    }
    Ok((applied, unreadable))
}

async fn reapply(db: &PgPool, deletion: &Deletion) -> Result<(), JobError> {
    let mut tx = db.begin().await?;
    match deletion.kind.as_str() {
        "ACCOUNT" => {
            lock_person(&mut tx, deletion.id).await?;
            if !is_being_deleted(&mut tx, deletion.id).await? {
                mark_deleted(&mut tx, deletion.id).await?;
                enqueue(&mut tx, &Job::EraseAccount(deletion.id), Duration::ZERO).await?;
            }
        }
        "CONTENT" => {
            remove_content(&mut tx, deletion.id, Some(deletion.micros)).await?;
            enqueue(&mut tx, &Job::EraseContent(deletion.id), Duration::ZERO).await?;
        }
        "COMMENT" => {
            sqlx::query("DELETE FROM comments WHERE id = $1").bind(deletion.id).execute(&mut *tx).await?;
        }
        "GROUP" => {
            let found: Option<i32> = sqlx::query_scalar("SELECT 1 FROM groups WHERE id = $1 FOR UPDATE")
                .bind(deletion.id)
                .fetch_optional(&mut *tx)
                .await?;
            if found.is_some() {
                delete_group(&mut tx, deletion.id).await?;
            }
        }
        _ => {
            sqlx::query("UPDATE posts SET deleted_at = now(), updated_at = now() WHERE id = $1 AND deleted_at IS NULL")
                .bind(deletion.id)
                .execute(&mut *tx)
                .await?;
            enqueue(&mut tx, &Job::ErasePost(deletion.id), Duration::ZERO).await?;
        }
    }
    // The file has these already. With a new time, a later repeat would also delete newer content.
    sqlx::query(
        "UPDATE jobs SET payload = payload || '{\"logged\": true}'
         WHERE payload->>'id' = $1 AND NOT payload ? 'logged' AND created_at = now()",
    )
    .bind(deletion.id.to_string())
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delays_double_up_to_a_day() {
        let delays: Vec<i64> = [1, 2, 3, 11, 12, i16::MAX].map(retry_seconds).to_vec();
        assert_eq!(delays, [60, 120, 240, 61440, 86400, 86400]);
    }

    #[test]
    fn log_lines() {
        let id = Uuid::from_u128(7);
        let read = parse(&format!("12 POST {id}")).unwrap();
        assert_eq!((read.micros, read.kind.as_str(), read.id), (12, "POST", id));
        for bad in ["", "12", "12 POST", "x POST 1", &format!("12 OTHER {id}"), &format!("12 POST {id} x")] {
            assert!(parse(bad).is_none(), "{bad}");
        }
    }
}
