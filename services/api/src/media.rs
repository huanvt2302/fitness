use std::{io::Cursor, time::Duration};

use axum::{
    Json, Router,
    extract::{Path, State, rejection::JsonRejection},
    http::{StatusCode, header},
    response::IntoResponse,
    routing::{delete, get, post},
};
use fitness_contracts::rest::{CreateUploadRequest, MediaInfo, MediaLink, UploadLink};
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, codecs::jpeg::JpegEncoder};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::{
    App,
    error::ApiError,
    jobs::{Job, enqueue},
    limits::Limit,
    shared::Member,
    store::Store,
};

const MAX_BYTES: u32 = 10 * 1024 * 1024;
const MAX_INPUT_SIDE: u32 = 10_000;
const MAX_DECODED_BYTES: u64 = 256 * 1024 * 1024;
const STORED_SIDE: u32 = 2048;
const JPEG_QUALITY: u8 = 85;
const UPLOAD_VALID: Duration = Duration::from_secs(5 * 60);
pub const LINK_VALID: Duration = Duration::from_secs(60);
/// Long after the row of a stored picture has been written, or has failed to be written.
const CHECK_STORED_AFTER: Duration = Duration::from_secs(60 * 60);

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
    if !["image/jpeg", "image/webp"].contains(&request.content_type.as_str()) {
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
pub async fn complete(
    State(app): State<App>,
    Member(viewer): Member,
    Path(id): Path<Uuid>,
) -> Result<Json<MediaInfo>, ApiError> {
    let store = app.store.as_ref().ok_or(ApiError::Unavailable)?;
    let mut db = app.db.acquire().await?;
    if let Upload::Ready(info) = find(&mut db, id, viewer).await? {
        return Ok(Json(info));
    }
    let key = format!("media/{}.jpg", Uuid::new_v4());
    // Committed before the file exists. If this request stops halfway, the job removes the file.
    let cleanup = Job::DeleteObject { key: key.clone(), only_if_unused: true };
    enqueue(&mut db, &cleanup, CHECK_STORED_AFTER).await?;
    drop(db);
    // The lock makes a repeated request wait and then return the first result.
    let mut tx = app.db.begin().await?;
    sqlx::query("SELECT 1 FROM post_media WHERE id = $1 FOR UPDATE").bind(id).execute(&mut *tx).await?;
    let upload_key = match find(&mut tx, id, viewer).await? {
        Upload::Ready(info) => return Ok(Json(info)),
        Upload::Waiting { key } => key,
    };
    let bytes =
        store.get(&upload_key, MAX_BYTES as usize).await?.ok_or(ApiError::Invalid("file", "notUploaded"))?;
    let picture = tokio::task::spawn_blocking(move || clean_picture(&bytes))
        .await
        .map_err(|_| ApiError::Storage("picture processing stopped".to_owned()))?;
    let Some(picture) = picture else {
        sqlx::query("UPDATE post_media SET status = 'REJECTED', updated_at = now() WHERE id = $1")
            .bind(id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        discard(store, &upload_key).await;
        return Err(ApiError::Invalid("file", "notAnImage"));
    };
    let size = i32::try_from(picture.bytes.len()).map_err(|_| ApiError::TooLarge)?;
    store.put(&key, "image/jpeg", picture.bytes).await?;
    sqlx::query(
        "UPDATE post_media SET status = 'READY', object_key = $2, content_type = 'image/jpeg',
           byte_size = $3, width = $4, height = $5, updated_at = now() WHERE id = $1",
    )
    .bind(id)
    .bind(&key)
    .bind(size)
    .bind(picture.width)
    .bind(picture.height)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    discard(store, &upload_key).await;
    Ok(Json(MediaInfo { media_id: id, width: picture.width, height: picture.height }))
}

fn upload_key(id: Uuid) -> String {
    format!("uploads/{id}")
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
    // The upload link may still be valid, so a file can arrive after this request.
    let original = Job::DeleteObject { key: upload_key(id), only_if_unused: true };
    enqueue(&mut tx, &original, UPLOAD_VALID * 2).await?;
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

/// The original may hold a location, so a failure is logged for follow-up. A storage rule also removes
/// everything under `uploads/` after one day.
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
    // The content decides the format. The declared type is not trusted.
    let mut reader = ImageReader::new(Cursor::new(bytes)).with_guessed_format().ok()?;
    if !matches!(reader.format()?, ImageFormat::Jpeg | ImageFormat::WebP) {
        return None;
    }
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_INPUT_SIDE);
    limits.max_image_height = Some(MAX_INPUT_SIDE);
    limits.max_alloc = Some(MAX_DECODED_BYTES);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().ok()?;
    let orientation = decoder.orientation().ok()?;
    let mut picture = DynamicImage::from_decoder(decoder).ok()?;
    picture.apply_orientation(orientation);
    if picture.width().max(picture.height()) > STORED_SIDE {
        picture = picture.resize(STORED_SIDE, STORED_SIDE, image::imageops::FilterType::Triangle);
    }
    let picture = picture.into_rgb8();
    let mut out = Vec::new();
    picture.write_with_encoder(JpegEncoder::new_with_quality(&mut out, JPEG_QUALITY)).ok()?;
    Some(Picture {
        bytes: out,
        width: i32::try_from(picture.width()).ok()?,
        height: i32::try_from(picture.height()).ok()?,
    })
}
