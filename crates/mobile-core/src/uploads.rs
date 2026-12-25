//! Posts on their way to the server. The draft ID is the post ID, so a post that is sent again stays one post.
//!
//! `attempts` counts requests that may have created the post. While it is zero, the server cannot know it.

use std::{sync::Arc, time::Duration};

use fitness_contracts::{
    DraftRequest, ErrorCode, FieldError, IpcError, PendingPost, Post, PostRequest, PostVisibility,
    PublishRequest, UploadState,
    rest::{CreatePostBody, CreateUploadRequest, MediaInfo, UploadLink},
};
use fitness_domain::social;
use sqlx::FromRow;
use uuid::Uuid;

use crate::{
    Account, CoreError, MobileCore,
    accounts::draft_name,
    api::{Call, is_final},
    core::locked,
    files, groups,
    storage::Storage,
    text::{id, invalid},
};

const FIRST_DELAY: Duration = Duration::from_secs(5);
const LONGEST_DELAY: Duration = Duration::from_secs(15 * 60);
/// A longer wait can only come from a changed clock.
const LONGEST_WAIT_MS: i64 = 24 * 60 * 60 * 1000;
/// The server forgets the ID of a deleted post after this time, and would create the post again.
const GIVE_UP_MS: i64 = 30 * 24 * 60 * 60 * 1000;
const JPEG: &str = "image/jpeg";

#[derive(FromRow)]
struct Row {
    post_id: String,
    media_id: String,
    caption: Option<String>,
    visibility: String,
    state: String,
    attempts: i64,
    last_error_key: Option<String>,
    created_at_ms: i64,
    group_id: Option<String>,
}

const COLUMNS: &str =
    "post_id, media_id, caption, visibility, state, attempts, last_error_key, created_at_ms, group_id";

impl Row {
    fn id(&self) -> Result<Uuid, CoreError> {
        Uuid::parse_str(&self.post_id).map_err(|_| CoreError::Corrupt("post id"))
    }

    fn group(&self) -> Result<Option<Uuid>, CoreError> {
        self.group_id.as_deref().map(id).transpose()
    }

    fn visibility(&self) -> PostVisibility {
        if self.group_id.is_some() {
            return PostVisibility::SelectedGroup;
        }
        match self.visibility.as_str() {
            "FRIENDS" => PostVisibility::Friends,
            "CLOSE_FRIENDS" => PostVisibility::CloseFriends,
            _ => PostVisibility::OnlyMe,
        }
    }

    async fn view(&self, storage: &Storage) -> Result<PendingPost, CoreError> {
        let state = match self.state.as_str() {
            "WAITING" => UploadState::Waiting,
            "UPLOADING" => UploadState::Uploading,
            _ => UploadState::Failed,
        };
        let group = match self.group()? {
            Some(group) => Some(groups::known(storage, group).await?),
            None => None,
        };
        Ok(PendingPost {
            post_id: self.id()?,
            caption: self.caption.clone(),
            visibility: self.visibility(),
            state,
            error_key: self.last_error_key.clone().filter(|_| state == UploadState::Failed),
            group,
        })
    }

    fn is_too_old(&self, now_ms: i64) -> bool {
        self.attempts > 0 && now_ms - self.created_at_ms > GIVE_UP_MS
    }
}

/// With a group the column `group_id` says who can see the post. An app that does not know it sends a private one.
fn visibility_text(value: PostVisibility) -> &'static str {
    match value {
        PostVisibility::OnlyMe | PostVisibility::SelectedGroup => "ONLY_ME",
        PostVisibility::Friends => "FRIENDS",
        PostVisibility::CloseFriends => "CLOSE_FRIENDS",
    }
}

/// For a broken rule the key of its field, because the general text only points at fields.
fn error_key(error: &CoreError) -> String {
    let error = IpcError::from(error);
    match error.fields.first() {
        Some(FieldError { field, reason }) if error.code == ErrorCode::Validation => {
            format!("field.{field}.{reason}")
        }
        _ => error.message_key,
    }
}

/// The keys that `error_key` gives for a broken rule about the picture or the words.
fn is_broken_rule(key: &str) -> bool {
    key == "error.validation" || (key.starts_with("field.") && !key.starts_with("field.groupId."))
}

enum Sent {
    Published,
    /// The post was deleted on the server, or its picture is gone here.
    Gone,
    /// It was stopped here before the server could know it. Whoever did that decides about its row.
    Stopped,
}

impl MobileCore {
    /// Saves the post on the phone and answers at once. It is sent in the background.
    pub async fn publish(&self, request: PublishRequest) -> Result<PendingPost, CoreError> {
        let account = self.signed_in().await?;
        let caption = request.caption.as_deref().map(social::caption).transpose()?.flatten();
        match (request.visibility, request.group_id) {
            (Some(PostVisibility::SelectedGroup), None) => return invalid("groupId", "required"),
            (Some(PostVisibility::SelectedGroup), Some(_)) | (_, None) => {}
            _ => return invalid("groupId", "invalid"),
        }
        let id = request.draft_id;
        if let Some(row) = self.row(&account, id).await? {
            return row.view(&account.storage).await;
        }
        if let Some(post) = locked(&account.published).get(&id) {
            return Ok(post.clone());
        }
        if !account.draft_file(id).exists() {
            return Err(CoreError::NotFound);
        }
        // Two quick taps can both come here. The second insert changes nothing. The new row is read in the same
        // step, because it can be on its way, or sent and gone, a moment later.
        let new: Option<Row> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "INSERT INTO pending_uploads (post_id, media_id, local_file, caption, visibility, state, created_at_ms,
               group_id)
             VALUES (?1, ?2, ?3, ?4, ?5, 'WAITING', ?6, ?7) ON CONFLICT (post_id) DO NOTHING RETURNING {COLUMNS}"
        )))
        .bind(id.to_string())
        .bind(Uuid::now_v7().to_string())
        .bind(draft_name(id))
        .bind(caption)
        .bind(visibility_text(request.visibility.unwrap_or(PostVisibility::OnlyMe)))
        .bind(self.0.clock.wall_ms())
        .bind(request.group_id.map(|id| id.to_string()))
        .fetch_optional(account.storage.writer())
        .await?;
        self.posts_changed();
        self.0.wake.notify_one();
        self.view_post(&account, id, new).await
    }

    /// The post as it was just written, or else as it is now.
    async fn view_post(
        &self,
        account: &Account,
        id: Uuid,
        written: Option<Row>,
    ) -> Result<PendingPost, CoreError> {
        let row = if written.is_some() { written } else { self.row(account, id).await? };
        match row {
            Some(row) => row.view(&account.storage).await,
            // It is noted as published before its row goes.
            None => locked(&account.published).get(&id).cloned().ok_or(CoreError::NotFound),
        }
    }

    /// Unsent posts, newest first. A post that leaves this list was published or cancelled.
    pub async fn pending_posts(&self) -> Result<Vec<PendingPost>, CoreError> {
        let account = self.signed_in().await?;
        let rows: Vec<Row> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {COLUMNS} FROM pending_uploads ORDER BY created_at_ms DESC, post_id DESC"
        )))
        .fetch_all(account.storage.reader())
        .await?;
        let mut posts = Vec::with_capacity(rows.len());
        for row in rows {
            posts.push(row.view(&account.storage).await?);
        }
        Ok(posts)
    }

    pub async fn retry_post(&self, request: PostRequest) -> Result<PendingPost, CoreError> {
        let account = self.signed_in().await?;
        let id = request.post_id;
        let Some(row) = self.row(&account, id).await? else {
            return self.view_post(&account, id, None).await;
        };
        if row.is_too_old(self.0.clock.wall_ms()) {
            return Err(CoreError::NotFound);
        }
        if row.last_error_key.as_deref().is_some_and(is_broken_rule) {
            // The server refused this picture for good. A new ID lets it check the picture again.
            self.new_media_id(&account, id).await?;
        }
        let waiting: Option<Row> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "UPDATE pending_uploads SET state = 'WAITING', next_attempt_ms = NULL, last_error_key = NULL
             WHERE post_id = ?1 AND state <> 'UPLOADING' RETURNING {COLUMNS}"
        )))
        .bind(id.to_string())
        .fetch_optional(account.storage.writer())
        .await?;
        locked(&account.failures).remove(&id);
        self.posts_changed();
        self.0.wake.notify_one();
        self.view_post(&account, id, waiting).await
    }

    /// Deletes an unsent post. If the server may have it already, it is deleted there first, which needs a
    /// connection. Until then the post stays on the phone and is not sent.
    pub async fn cancel_post(&self, request: PostRequest) -> Result<(), CoreError> {
        let account = self.signed_in().await?;
        let id = request.post_id;
        self.row(&account, id).await?.ok_or(CoreError::NotFound)?;
        self.hold(&account, id).await?;
        account.interrupted.send_modify(|n| *n += 1);
        let _sending = account.sending.lock().await;
        // It may have been published while this waited.
        let row = self.row(&account, id).await?;
        if row.as_ref().is_none_or(|row| row.attempts > 0) {
            match self.call::<()>(&account, Call::delete(format!("/posts/{id}"))).await {
                Err(error) if error.status() != Some(404) => {
                    self.posts_changed();
                    return Err(error);
                }
                _ => {}
            }
            self.forget_post(&account, id).await?;
        }
        self.delete_row(&account, id).await?;
        self.posts_changed();
        if let Some(row) = row {
            // Only a courtesy: the server deletes unused pictures after a day.
            let (core, account) = (self.clone(), account.clone());
            tokio::spawn(async move {
                let call = Call::delete(format!("/media/{}", row.media_id));
                let _ = core.call::<()>(&account, call).await;
            });
        }
        Ok(())
    }

    pub async fn discard_draft(&self, request: DraftRequest) -> Result<(), CoreError> {
        let account = self.signed_in().await?;
        if self.row(&account, request.draft_id).await?.is_some() {
            return Err(CoreError::Conflict("the draft is being published"));
        }
        Ok(files::remove(&account.draft_file(request.draft_id))?)
    }

    /// Uploads a picture under an ID chosen here. A repeated call continues where the last one stopped.
    pub(crate) async fn upload_media(
        &self,
        account: &Arc<Account>,
        id: Uuid,
        bytes: Vec<u8>,
    ) -> Result<MediaInfo, CoreError> {
        let byte_size = u32::try_from(bytes.len()).map_err(|_| CoreError::Corrupt("picture"))?;
        let body = CreateUploadRequest { id, content_type: JPEG.to_owned(), byte_size };
        match self.call::<UploadLink>(account, Call::post("/media/uploads").body(&body)?).await {
            Ok(link) => self.http()?.put_file(&link.url, JPEG, bytes).await?,
            // The server has the file already, and only its answer was lost.
            Err(error) if error.status() == Some(409) => {}
            Err(error) => return Err(name_too_large(error)),
        }
        self.call(account, Call::post(format!("/media/{id}/complete"))).await.map_err(name_too_large)
    }
}

// Sending in the background

impl MobileCore {
    /// Sends every post that is due and returns the time until the next one is.
    pub(crate) async fn send_due_posts(&self) -> Option<Duration> {
        let account = self.signed_in().await.ok()?;
        let mut stopped = account.stopped.subscribe();
        let work = async {
            loop {
                let _sending = account.sending.lock().await;
                match self.next_due(&account).await {
                    Ok(Some(row)) => {
                        if !self.log("save the state of a post", self.send_and_record(&account, &row).await) {
                            return Some(FIRST_DELAY);
                        }
                    }
                    Ok(None) => return self.next_wait(&account).await,
                    Err(error) => {
                        tracing::error!(%error, "could not read waiting posts");
                        return Some(FIRST_DELAY);
                    }
                }
            }
        };
        tokio::select! {
            wait = work => wait,
            _ = stopped.wait_for(|stopped| *stopped) => None,
        }
    }

    async fn next_due(&self, account: &Account) -> Result<Option<Row>, CoreError> {
        let now = self.0.clock.wall_ms();
        Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {COLUMNS} FROM pending_uploads
             WHERE state IN ('WAITING','UPLOADING')
               AND (next_attempt_ms IS NULL OR next_attempt_ms <= ?1 OR next_attempt_ms > ?2)
             ORDER BY created_at_ms, post_id LIMIT 1"
        )))
        .bind(now)
        .bind(now + LONGEST_WAIT_MS)
        .fetch_optional(account.storage.reader())
        .await?)
    }

    async fn next_wait(&self, account: &Account) -> Option<Duration> {
        let next: Result<Option<i64>, _> =
            sqlx::query_scalar("SELECT MIN(next_attempt_ms) FROM pending_uploads WHERE state = 'WAITING'")
                .fetch_one(account.storage.reader())
                .await;
        let wait = next.ok()?? - self.0.clock.wall_ms();
        Some(Duration::from_millis(u64::try_from(wait).unwrap_or(0)).max(Duration::from_millis(100)))
    }

    async fn send_and_record(&self, account: &Arc<Account>, row: &Row) -> Result<(), CoreError> {
        let id = row.id()?;
        if row.is_too_old(self.0.clock.wall_ms()) {
            return self.fail(account, id, "error.notFound").await;
        }
        let taken = sqlx::query(
            "UPDATE pending_uploads SET state = 'UPLOADING' WHERE post_id = ?1 AND state <> 'FAILED'",
        )
        .bind(&row.post_id)
        .execute(account.storage.writer())
        .await?;
        if taken.rows_affected() == 0 {
            return Ok(());
        }
        self.posts_changed();
        match self.send(account, id, row).await {
            Ok(Sent::Published) => {
                let post = PendingPost {
                    state: UploadState::Published,
                    error_key: None,
                    ..row.view(&account.storage).await?
                };
                locked(&account.published).insert(id, post);
                self.delete_row(account, id).await?;
            }
            Ok(Sent::Gone) => {
                // A cancelled post keeps its row until the server has answered the cancellation.
                if self.row(account, id).await?.is_some_and(|row| row.state != "FAILED") {
                    self.delete_row(account, id).await?;
                }
            }
            Ok(Sent::Stopped) => {}
            Err(error) if is_final(&error) => {
                tracing::warn!(%error, "a post was refused");
                self.fail(account, id, &error_key(&error)).await?;
            }
            Err(error) => self.wait(account, id, &error).await?,
        }
        self.posts_changed();
        Ok(())
    }

    async fn send(&self, account: &Arc<Account>, id: Uuid, row: &Row) -> Result<Sent, CoreError> {
        // The picture goes only when a post is settled. Its row should have followed.
        let Some(bytes) = files::read(&account.draft_file(id))? else { return Ok(Sent::Gone) };
        let mut media_id = Uuid::parse_str(&row.media_id).map_err(|_| CoreError::Corrupt("media id"))?;
        let mut second = false;
        loop {
            let mut interrupted = account.interrupted.subscribe();
            let uploaded = tokio::select! {
                result = self.upload_media(account, media_id, bytes.clone()) => result,
                _ = interrupted.changed() => {
                    // Another post was cancelled, or this one. The next step finds out.
                    if self.is_held(account, id).await? { return Ok(Sent::Stopped) }
                    continue;
                }
            };
            let result = match uploaded {
                Ok(_) => self.create(account, id, media_id, row).await,
                // The picture ID is not usable, for example because it belongs to someone else.
                Err(error) if error.status() == Some(404) => Err(refused(422, "mediaIds", "notReady")),
                Err(error) => Err(error),
            };
            match result {
                Err(error) if error.names("mediaIds", "notReady") && !second => {
                    second = true;
                    media_id = self.new_media_id(account, id).await?;
                }
                result => return result,
            }
        }
    }

    async fn create(
        &self,
        account: &Arc<Account>,
        id: Uuid,
        media_id: Uuid,
        row: &Row,
    ) -> Result<Sent, CoreError> {
        // Counted before sending, and only if nobody has cancelled the post.
        let counted = sqlx::query(
            "UPDATE pending_uploads SET attempts = attempts + 1 WHERE post_id = ?1 AND state = 'UPLOADING'",
        )
        .bind(id.to_string())
        .execute(account.storage.writer())
        .await?;
        if counted.rows_affected() == 0 {
            return Ok(Sent::Stopped);
        }
        let body = CreatePostBody {
            id,
            media_ids: vec![media_id],
            caption: row.caption.clone(),
            visibility: Some(row.visibility()),
            group_id: row.group()?,
        };
        match self.call::<Post>(account, Call::post("/posts").body(&body)?).await {
            Ok(_) => Ok(Sent::Published),
            // Deleted meanwhile, perhaps on another phone. Sending it again would bring it back.
            Err(error) if error.status() == Some(404) => Ok(Sent::Gone),
            Err(error) => {
                if matches!(error, CoreError::Offline { maybe_sent: false }) {
                    sqlx::query("UPDATE pending_uploads SET attempts = attempts - 1 WHERE post_id = ?1")
                        .bind(id.to_string())
                        .execute(account.storage.writer())
                        .await?;
                }
                Err(error)
            }
        }
    }

    async fn wait(&self, account: &Account, id: Uuid, error: &CoreError) -> Result<(), CoreError> {
        let failures = {
            let mut all = locked(&account.failures);
            let count = all.entry(id).or_insert(0);
            *count += 1;
            *count
        };
        let mut delay = FIRST_DELAY.saturating_mul(1 << (failures - 1).min(10)).min(LONGEST_DELAY);
        if let CoreError::RateLimited { wait: Some(wait) } = error {
            delay = delay.max(*wait);
        }
        let next = self.0.clock.wall_ms() + i64::try_from(delay.as_millis()).unwrap_or(LONGEST_WAIT_MS);
        sqlx::query(
            "UPDATE pending_uploads SET state = 'WAITING', next_attempt_ms = ?2, last_error_key = ?3
             WHERE post_id = ?1 AND state = 'UPLOADING'",
        )
        .bind(id.to_string())
        .bind(next)
        .bind(error_key(error))
        .execute(account.storage.writer())
        .await?;
        Ok(())
    }

    async fn fail(&self, account: &Account, id: Uuid, key: &str) -> Result<(), CoreError> {
        sqlx::query("UPDATE pending_uploads SET state = 'FAILED', last_error_key = ?2 WHERE post_id = ?1")
            .bind(id.to_string())
            .bind(key)
            .execute(account.storage.writer())
            .await?;
        self.posts_changed();
        Ok(())
    }

    /// Stops a post from being sent without deleting it.
    async fn hold(&self, account: &Account, id: Uuid) -> Result<(), CoreError> {
        self.fail(account, id, "error.offline").await
    }

    async fn is_held(&self, account: &Account, id: Uuid) -> Result<bool, CoreError> {
        Ok(self.row(account, id).await?.is_none_or(|row| row.state == "FAILED"))
    }

    async fn row(&self, account: &Account, id: Uuid) -> Result<Option<Row>, CoreError> {
        Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {COLUMNS} FROM pending_uploads WHERE post_id = ?1"
        )))
        .bind(id.to_string())
        .fetch_optional(account.storage.reader())
        .await?)
    }

    async fn new_media_id(&self, account: &Account, post: Uuid) -> Result<Uuid, CoreError> {
        let id = Uuid::now_v7();
        sqlx::query("UPDATE pending_uploads SET media_id = ?2 WHERE post_id = ?1")
            .bind(post.to_string())
            .bind(id.to_string())
            .execute(account.storage.writer())
            .await?;
        Ok(id)
    }

    /// Deletes a settled post with its picture. Nobody sees the one without the other. After a stop in between,
    /// the next start deletes what is left.
    async fn delete_row(&self, account: &Account, id: Uuid) -> Result<(), CoreError> {
        let mut tx = account.storage.writer().begin().await?;
        sqlx::query("DELETE FROM pending_uploads WHERE post_id = ?1")
            .bind(id.to_string())
            .execute(&mut *tx)
            .await?;
        self.log("delete a used picture", files::remove(&account.draft_file(id)));
        tx.commit().await?;
        locked(&account.failures).remove(&id);
        Ok(())
    }
}

// Deleting posts and all content

impl MobileCore {
    /// After the post was deleted on the server: a copy that still waits must not create it again.
    pub(crate) async fn drop_post(&self, account: &Arc<Account>, id: Uuid) -> Result<(), CoreError> {
        if self.row(account, id).await?.is_none() {
            return Ok(());
        }
        self.hold(account, id).await?;
        account.interrupted.send_modify(|n| *n += 1);
        let _sending = account.sending.lock().await;
        self.delete_row(account, id).await?;
        self.posts_changed();
        Ok(())
    }

    /// Stops all posts that wait and returns their IDs.
    pub(crate) async fn hold_posts(&self, account: &Arc<Account>) -> Result<Vec<String>, CoreError> {
        let held = sqlx::query_scalar(
            "UPDATE pending_uploads SET state = 'FAILED', last_error_key = 'error.offline'
             WHERE state <> 'FAILED' RETURNING post_id",
        )
        .fetch_all(account.storage.writer())
        .await?;
        account.interrupted.send_modify(|n| *n += 1);
        self.posts_changed();
        Ok(held)
    }

    pub(crate) async fn release_posts(&self, account: &Account, held: &[String]) -> Result<(), CoreError> {
        for id in held {
            sqlx::query(
                "UPDATE pending_uploads SET state = 'WAITING', last_error_key = NULL WHERE post_id = ?1",
            )
            .bind(id)
            .execute(account.storage.writer())
            .await?;
        }
        self.posts_changed();
        self.0.wake.notify_one();
        Ok(())
    }

    pub(crate) async fn drop_all_posts(&self, account: &Arc<Account>) -> Result<(), CoreError> {
        let ids: Vec<String> = sqlx::query_scalar("SELECT post_id FROM pending_uploads")
            .fetch_all(account.storage.reader())
            .await?;
        for id in ids {
            self.delete_row(account, Uuid::parse_str(&id).map_err(|_| CoreError::Corrupt("post id"))?)
                .await?;
        }
        self.posts_changed();
        Ok(())
    }
}

/// The server's 413 names no field.
fn name_too_large(error: CoreError) -> CoreError {
    if error.status() == Some(413) { refused(413, "file", "tooLarge") } else { error }
}

fn refused(status: u16, field: &str, reason: &str) -> CoreError {
    let field = FieldError { field: field.to_owned(), reason: reason.to_owned() };
    CoreError::Refused { status, code: ErrorCode::Validation, fields: vec![field] }
}
