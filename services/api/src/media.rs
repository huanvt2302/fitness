use std::{
    collections::HashMap,
    io::Cursor,
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

use axum::{
    Json, Router,
    extract::{State, rejection::JsonRejection},
    http::{StatusCode, header},
    response::IntoResponse,
    routing::{delete, get, post},
};
use fitness_contracts::rest::{CreateUploadRequest, MediaInfo, MediaLink, UploadLink};
use image::{
    DynamicImage, ImageDecoder,
    codecs::jpeg::{JpegDecoder, JpegEncoder},
};
use sqlx::PgConnection;
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use uuid::Uuid;

use crate::{
    App,
    error::ApiError,
    jobs::{Job, enqueue},
    limits::Limit,
    shared::{Member, Path},
    store::Store,
};

const MAX_BYTES: u32 = 10 * 1024 * 1024;
const MAX_INPUT_SIDE: u32 = 10_000;
/// The phone sends at most 2048 by 2048.
const MAX_INPUT_PIXELS: u64 = 6_000_000;
const STORED_SIDE: u32 = 2048;
const JPEG_QUALITY: u8 = 85;
const UPLOAD_VALID: Duration = Duration::from_secs(5 * 60);
pub const LINK_VALID: Duration = Duration::from_secs(60);
/// Long after the row of a stored picture has been written, or has failed to be written.
const CHECK_STORED_AFTER: Duration = Duration::from_secs(60 * 60);

/// Pictures that are processed at the same time. The server has 512 MB. The whole container took at most 374 MB,
/// with square pictures of 2449 by 2449. This needs the memory setting in the Dockerfile.
const TURNS: usize = 3;
/// Requests that may wait for a turn. The phone waits 30 seconds for an answer.
const WAITING: usize = 30;
/// Pictures of one person that wait or are processed, so that nobody takes all places. The phone sends posts one
/// after another, and at most a profile picture besides.
const PER_PERSON: usize = 4;

pub struct Turns {
    working: Arc<Semaphore>,
    waiting: Semaphore,
    /// Only people who have a picture here.
    people: Arc<Mutex<HashMap<Uuid, usize>>>,
}

/// Lasts until it is dropped.
pub(crate) struct Turn {
    _working: OwnedSemaphorePermit,
    _place: Place,
}

/// One of the places of a person, until it is dropped.
struct Place {
    people: Arc<Mutex<HashMap<Uuid, usize>>>,
    person: Uuid,
}

impl Drop for Place {
    fn drop(&mut self) {
        let mut people = self.people.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(count) = people.get_mut(&self.person) {
            *count -= 1;
            if *count == 0 {
                people.remove(&self.person);
            }
        }
    }
}

impl Default for Turns {
    fn default() -> Self {
        Self {
            working: Arc::new(Semaphore::new(TURNS)),
            waiting: Semaphore::new(WAITING),
            people: Arc::default(),
        }
    }
}

impl Turns {
    async fn next(&self, person: Uuid) -> Result<Turn, ApiError> {
        let place = self.place(person).ok_or_else(|| {
            tracing::warn!("one person has too many pictures waiting, so another was sent away");
            ApiError::Busy
        })?;
        let _waiting = self.waiting.try_acquire().map_err(|_| {
            tracing::warn!("too many pictures are waiting, so another was sent away");
            ApiError::Busy
        })?;
        let working = self.working.clone().acquire_owned().await.map_err(|_| ApiError::Unavailable)?;
        Ok(Turn { _working: working, _place: place })
    }

    fn place(&self, person: Uuid) -> Option<Place> {
        let mut people = self.people.lock().unwrap_or_else(PoisonError::into_inner);
        let count = people.entry(person).or_default();
        if *count == PER_PERSON {
            return None;
        }
        *count += 1;
        Some(Place { people: self.people.clone(), person })
    }
}

pub fn routes() -> Router<App> {
    Router::new()
        .route("/media/uploads", post(create_upload))
        .route("/media/{id}", delete(remove))
        .route("/media/{id}/complete", post(complete))
        .route("/posts/{post}/media/{media}", get(link))
}

pub async fn create_upload(
    State(app): State<App>,
    Member(viewer): Member,
    body: Result<Json<CreateUploadRequest>, JsonRejection>,
) -> Result<impl IntoResponse, ApiError> {
    app.limits.check(viewer, Limit::Upload)?;
    let store = app.store.as_ref().ok_or(ApiError::Unavailable)?;
    let Json(request) = body?;
    if !(request.content_type == "image/jpeg") {
        return Err(ApiError::Invalid("contentType", "unsupported"));
    }
    if request.byte_size == 0 {
        return Err(ApiError::Invalid("byteSize", "empty"));
    }
    if request.byte_size > MAX_BYTES {
        return Err(ApiError::TooLarge);
    }
    let key = upload_key(request.id);
    sqlx::query(
        "INSERT INTO post_media (id, owner_id, object_key, status, content_type)
         VALUES ($1, $2, $3, 'AWAITING_UPLOAD', $4) ON CONFLICT (id) DO NOTHING",
    )
    .bind(request.id)
    .bind(viewer)
    .bind(&key)
    .bind(&request.content_type)
    .execute(&app.db)
    .await?;
    let same: bool = sqlx::query_scalar(
        "SELECT owner_id = $2 AND status = 'AWAITING_UPLOAD' AND content_type = $3
         FROM post_media WHERE id = $1",
    )
    .bind(request.id)
    .bind(viewer)
    .bind(&request.content_type)
    .fetch_one(&app.db)
    .await?;
    if !same {
        return Err(ApiError::Conflict);
    }
    let url = store.upload_url(&key, &request.content_type, request.byte_size, UPLOAD_VALID);
    let link = UploadLink { media_id: request.id, url, expires_in_seconds: UPLOAD_VALID.as_secs() };
    Ok((StatusCode::CREATED, [(header::CACHE_CONTROL, "no-store")], Json(link)))
}

enum Upload {
    Ready(MediaInfo),
    Waiting { key: String },
}

async fn find(db: &mut PgConnection, id: Uuid, owner: Uuid) -> Result<Upload, ApiError> {
    let row: Option<(String, String, Option<i32>, Option<i32>)> = sqlx::query_as(
        "SELECT status, object_key, width, height FROM post_media WHERE id = $1 AND owner_id = $2",
    )
    .bind(id)
    .bind(owner)
    .fetch_optional(db)
    .await?;
    let (status, key, width, height) = row.ok_or(ApiError::NotFound)?;
    match (status.as_str(), width, height) {
        ("READY", Some(width), Some(height)) => Ok(Upload::Ready(MediaInfo { media_id: id, width, height })),
        ("AWAITING_UPLOAD", ..) => Ok(Upload::Waiting { key }),
        _ => Err(ApiError::Invalid("file", "notAnImage")),
    }
}

/// Stores a new picture made from the uploaded one. Metadata such as the location is not copied.
///
/// No database connection is held while storage or the processor is busy. Two requests may therefore do the
/// same work, and the one that saves its row first wins.
pub async fn complete(
    State(app): State<App>,
    Member(viewer): Member,
    Path(id): Path<Uuid>,
) -> Result<Json<MediaInfo>, ApiError> {
    let store = app.store.as_ref().ok_or(ApiError::Unavailable)?;
    let find = async || find(&mut *app.db.acquire().await?, id, viewer).await;
    let upload_key = match find().await? {
        Upload::Ready(info) => return Ok(Json(info)),
        Upload::Waiting { key } => key,
    };
    let Some((picture, turn)) = process(&app, store, &upload_key, clean_picture).await? else {
        // Never sent, or deleted by another request that has just finished with it.
        return result_so_far(find().await?);
    };
    let Some(picture) = picture else {
        let rejected = sqlx::query(
            "UPDATE post_media SET status = 'REJECTED', updated_at = now()
             WHERE id = $1 AND status = 'AWAITING_UPLOAD'",
        )
        .bind(id)
        .execute(&app.db)
        .await?;
        if rejected.rows_affected() == 1 {
            discard(store, &upload_key).await;
        }
        return result_so_far(find().await?);
    };
    let size = i32::try_from(picture.bytes.len()).map_err(|_| ApiError::TooLarge)?;
    let key = format!("media/{}.jpg", Uuid::new_v4());
    // Committed before the file exists. If this request stops halfway or is not the first, the job removes
    // the file.
    let cleanup = Job::DeleteObject { key: key.clone(), only_if_unused: true };
    enqueue(&mut *app.db.acquire().await?, &cleanup, CHECK_STORED_AFTER).await?;
    store.put(&key, "image/jpeg", picture.bytes).await?;
    drop(turn);
    let mut tx = app.db.begin().await?;
    let saved = sqlx::query(
        "UPDATE post_media SET status = 'READY', object_key = $2, content_type = 'image/jpeg',
           byte_size = $3, width = $4, height = $5, updated_at = now()
         WHERE id = $1 AND status = 'AWAITING_UPLOAD'",
    )
    .bind(id)
    .bind(&key)
    .bind(size)
    .bind(picture.width)
    .bind(picture.height)
    .execute(&mut *tx)
    .await?;
    if saved.rows_affected() == 0 {
        drop(tx);
        return result_so_far(find().await?);
    }
    forget_upload(&mut tx, id).await?;
    tx.commit().await?;
    discard(store, &upload_key).await;
    Ok(Json(MediaInfo { media_id: id, width: picture.width, height: picture.height }))
}

/// What another request made of the upload in the meantime. For a rejected one, [`find`] gave an error already.
fn result_so_far(upload: Upload) -> Result<Json<MediaInfo>, ApiError> {
    match upload {
        Upload::Ready(info) => Ok(Json(info)),
        Upload::Waiting { .. } => Err(ApiError::Invalid("file", "notUploaded")),
    }
}

/// Downloads a file and works on it when it is its turn. `None` when there is no file. The caller keeps the turn
/// until the result has left the memory.
pub(crate) async fn process<T: Send + 'static>(
    app: &App,
    store: &Store,
    key: &str,
    work: fn(&[u8]) -> T,
) -> Result<Option<(T, Turn)>, ApiError> {
    let stopped = |_| ApiError::Storage("picture processing stopped".to_owned());
    let owner: Option<Uuid> = sqlx::query_scalar("SELECT owner_id FROM post_media WHERE object_key = $1")
        .bind(key)
        .fetch_optional(&app.db)
        .await?;
    // The picture was finished, used or deleted in the meantime.
    let Some(owner) = owner else { return Ok(None) };
    let turn = app.turns.next(owner).await?;
    let Some(bytes) = store.get(key, MAX_BYTES as usize).await? else { return Ok(None) };
    let result = tokio::task::spawn_blocking(move || {
        // The work goes on when the caller has gone, so the turn goes with it and not with the request.
        (work(&bytes), turn)
    });
    result.await.map(Some).map_err(stopped)
}

pub(crate) fn upload_key(id: Uuid) -> String {
    format!("uploads/{id}")
}

/// The upload link may still be valid, so the original can arrive again after it was deleted or used.
pub(crate) async fn forget_upload(db: &mut PgConnection, id: Uuid) -> Result<(), ApiError> {
    enqueue(db, &Job::DeleteObject { key: upload_key(id), only_if_unused: true }, UPLOAD_VALID * 2).await
}

/// Deletes a picture that no post uses.
async fn remove(
    State(app): State<App>,
    Member(viewer): Member,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    let mut tx = app.db.begin().await?;
    let used: bool = sqlx::query_scalar(
        "SELECT post_id IS NOT NULL FROM post_media WHERE id = $1 AND owner_id = $2 FOR UPDATE",
    )
    .bind(id)
    .bind(viewer)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(ApiError::NotFound)?;
    if used {
        return Err(ApiError::Conflict);
    }
    let key: String = sqlx::query_scalar("DELETE FROM post_media WHERE id = $1 RETURNING object_key")
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
    enqueue(&mut tx, &Job::DeleteObject { key, only_if_unused: true }, Duration::ZERO).await?;
    forget_upload(&mut tx, id).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn link(
    State(app): State<App>,
    Member(viewer): Member,
    Path((post, media)): Path<(Uuid, Uuid)>,
) -> Result<impl IntoResponse, ApiError> {
    let store = app.store.as_ref().ok_or(ApiError::Unavailable)?;
    let key: String = sqlx::query_scalar(
        "SELECT object_key FROM post_media
         WHERE id = $1 AND post_id = $2 AND status = 'READY' AND can_view_post($3, $2)",
    )
    .bind(media)
    .bind(post)
    .bind(viewer)
    .fetch_optional(&app.db)
    .await?
    .ok_or(ApiError::NotFound)?;
    let link = MediaLink { url: store.read_url(&key, LINK_VALID), expires_in_seconds: LINK_VALID.as_secs() };
    Ok(([(header::CACHE_CONTROL, "no-store")], Json(link)))
}

/// The original may hold a location, so it goes at once. If this fails, a job does it later.
async fn discard(store: &Store, key: &str) {
    if let Err(error) = store.delete(key).await {
        tracing::error!(%error, "an original upload was not deleted");
    }
}

struct Picture {
    bytes: Vec<u8>,
    width: i32,
    height: i32,
}

fn clean_picture(bytes: &[u8]) -> Option<Picture> {
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_INPUT_SIDE);
    limits.max_image_height = Some(MAX_INPUT_SIDE);
    let mut decoder = JpegDecoder::new(Cursor::new(bytes)).ok()?;
    decoder.set_limits(limits).ok()?;
    // The decoder keeps no limit of its own on memory, and a file of 40 bytes can hold a huge picture.
    let (width, height) = decoder.dimensions();
    if u64::from(width) * u64::from(height) > MAX_INPUT_PIXELS {
        return None;
    }
    let orientation = decoder.orientation().ok()?;
    // Smaller first, because each of the other steps makes a copy.
    let mut picture = DynamicImage::from(DynamicImage::from_decoder(decoder).ok()?.into_rgb8());
    if picture.width().max(picture.height()) > STORED_SIDE {
        picture = picture.resize(STORED_SIDE, STORED_SIDE, image::imageops::FilterType::Triangle);
    }
    picture.apply_orientation(orientation);
    let picture = picture.into_rgb8();
    let mut out = Vec::new();
    picture.write_with_encoder(JpegEncoder::new_with_quality(&mut out, JPEG_QUALITY)).ok()?;
    Some(Picture {
        bytes: out,
        width: i32::try_from(picture.width()).ok()?,
        height: i32::try_from(picture.height()).ok()?,
    })
}
