use std::{io::Cursor, time::Duration};

use axum::{
    Json, Router,
    extract::{Path, State, rejection::JsonRejection},
    http::{StatusCode, header},
    response::IntoResponse,
    routing::{get, post},
};
use fitness_contracts::rest::{CreateUploadRequest, MediaInfo, MediaLink, UploadLink};
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, codecs::jpeg::JpegEncoder};
use uuid::Uuid;

use crate::{App, auth::Viewer, error::ApiError, store::Store};

const MAX_BYTES: u32 = 10 * 1024 * 1024;
const MAX_INPUT_SIDE: u32 = 10_000;
const MAX_DECODED_BYTES: u64 = 256 * 1024 * 1024;
const STORED_SIDE: u32 = 2048;
const JPEG_QUALITY: u8 = 85;
const UPLOAD_VALID: Duration = Duration::from_secs(5 * 60);
const LINK_VALID: Duration = Duration::from_secs(60);

pub fn routes() -> Router<App> {
    Router::new()
        .route("/media/uploads", post(create_upload))
        .route("/media/{id}/complete", post(complete))
        .route("/posts/{post}/media/{media}", get(link))
}

pub async fn create_upload(
    State(app): State<App>,
    Viewer(viewer): Viewer,
    body: Result<Json<CreateUploadRequest>, JsonRejection>,
) -> Result<impl IntoResponse, ApiError> {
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
    let key = format!("uploads/{}", request.id);
    sqlx::query(
        "INSERT INTO post_media (id, owner_id, object_key, status, content_type)
         VALUES ($1, $2, $3, 'AWAITING_UPLOAD', $4) ON CONFLICT (id) DO NOTHING",
    )
    .bind(request.id)
    .bind(viewer)
    .bind(&key)
    .bind(&request.content_type)
    .execute(&app.db)
    .await
    .map_err(|error| match &error {
        // A valid token whose person has no profile yet.
        sqlx::Error::Database(db) if db.is_foreign_key_violation() => ApiError::Unauthenticated,
        _ => error.into(),
    })?;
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

/// Stores a new picture made from the uploaded one. Metadata such as the location is not copied.
pub async fn complete(
    State(app): State<App>,
    Viewer(viewer): Viewer,
    Path(id): Path<Uuid>,
) -> Result<Json<MediaInfo>, ApiError> {
    let store = app.store.as_ref().ok_or(ApiError::Unavailable)?;
    // The lock makes a repeated request wait and then return the first result.
    let mut tx = app.db.begin().await?;
    let row: Option<(String, String, Option<i32>, Option<i32>)> = sqlx::query_as(
        "SELECT status, object_key, width, height FROM post_media
         WHERE id = $1 AND owner_id = $2 FOR UPDATE",
    )
    .bind(id)
    .bind(viewer)
    .fetch_optional(&mut *tx)
    .await?;
    let (status, upload_key, width, height) = row.ok_or(ApiError::NotFound)?;
    match (status.as_str(), width, height) {
        ("READY", Some(width), Some(height)) => return Ok(Json(MediaInfo { media_id: id, width, height })),
        ("AWAITING_UPLOAD", ..) => {}
        _ => return Err(ApiError::Invalid("file", "notAnImage")),
    }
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
    let key = format!("media/{}.jpg", Uuid::new_v4());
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

pub async fn link(
    State(app): State<App>,
    Viewer(viewer): Viewer,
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
