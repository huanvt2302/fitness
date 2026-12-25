//! One's own profile and picture, and deleting content and the account.

use std::{error::Error, io::Cursor, time::Duration};

use axum::{
    Json, Router,
    extract::{State, rejection::JsonRejection},
    http::StatusCode,
    routing::{delete, get, post, put},
};
use fitness_contracts::{
    MyProfile, PostVisibility, UpdateProfileRequest,
    rest::{CreateProfileBody, MediaIdBody},
};
use fitness_domain::social::{TERMS_VERSION, bio, display_name, username};
use image::{ImageFormat, ImageReader, codecs::jpeg::JpegEncoder, imageops::FilterType};
use sqlx::{PgConnection, PgPool, Row, postgres::PgRow};
use uuid::Uuid;

use crate::{
    App,
    auth::{AuthAdmin, SignIn, Viewer},
    error::ApiError,
    events, groups,
    jobs::{Job, enqueue},
    limits::Limit,
    media::{forget_upload, process},
    shared::{Member, activities, activity_text, not_widened_by, visibility, visibility_text},
};

const AVATAR_SIDE: u32 = 512;
const AVATAR_QUALITY: u8 = 85;
const UNUSED_AFTER: Duration = Duration::from_secs(60 * 60);

pub fn routes() -> Router<App> {
    Router::new()
        .route("/me", get(me).post(create).patch(update))
        .route("/me/avatar", put(set_avatar).delete(remove_avatar))
        .route("/me/content", delete(delete_content))
        .route("/me/deletion", post(delete_account))
}

// Profile

async fn me(State(app): State<App>, Viewer(viewer): Viewer) -> Result<Json<MyProfile>, ApiError> {
    app.limits.check(viewer, Limit::Read)?;
    let mut db = app.db.acquire().await?;
    if is_being_deleted(&mut db, viewer).await? {
        return Err(DELETING);
    }
    my_profile(&mut db, viewer).await.map(Json)
}

async fn create(
    State(app): State<App>,
    Viewer(viewer): Viewer,
    body: Result<Json<CreateProfileBody>, JsonRejection>,
) -> Result<Json<MyProfile>, ApiError> {
    app.limits.check(viewer, Limit::Write)?;
    let Json(request) = body?;
    let mut tx = app.db.begin().await?;
    lock_person(&mut tx, viewer).await?;
    if is_being_deleted(&mut tx, viewer).await? {
        return Err(DELETING);
    }
    let name = username(&request.username)?;
    let shown = display_name(&request.display_name)?;
    if !request.adult_confirmed {
        return Err(ApiError::Invalid("adultConfirmed", "required"));
    }
    if request.terms_version != TERMS_VERSION {
        return Err(ApiError::Invalid("termsVersion", "unknown"));
    }
    match my_profile(&mut tx, viewer).await {
        Ok(profile) if profile.username == name && profile.display_name == shown => return Ok(Json(profile)),
        Ok(_) => return Err(ApiError::Conflict),
        Err(ApiError::NotFound) => {}
        Err(error) => return Err(error),
    }
    let added = sqlx::query(
        "INSERT INTO profiles (id, username, display_name, adult_confirmed_at, terms_version, terms_accepted_at)
         VALUES ($1, $2, $3, now(), $4, now()) ON CONFLICT (username) DO NOTHING",
    )
    .bind(viewer)
    .bind(name)
    .bind(shown)
    .bind(TERMS_VERSION)
    .execute(&mut *tx)
    .await?;
    if added.rows_affected() == 0 {
        return Err(ApiError::ConflictIn("username", "taken"));
    }
    let profile = my_profile(&mut tx, viewer).await?;
    tx.commit().await?;
    Ok(Json(profile))
}

/// As for posts. After a refusal, each of the two privacy values counts alone. A new picture raises no revision,
/// because it cannot undo anything that is changed here.
async fn update(
    State(app): State<App>,
    Member(viewer): Member,
    body: Result<Json<UpdateProfileRequest>, JsonRejection>,
) -> Result<Json<MyProfile>, ApiError> {
    let Json(request) = body?;
    if request.default_visibility == Some(PostVisibility::SelectedGroup) {
        return Err(ApiError::Invalid("defaultVisibility", "invalid"));
    }
    let name = request.display_name.as_deref().map(display_name).transpose()?;
    // The outer `Option` says whether to change it, the inner one whether there is a text.
    let about = request.bio.as_deref().map(bio).transpose()?;
    let preferred = request.preferred_activities.map(|kinds| {
        let mut texts: Vec<String> = Vec::new();
        for text in kinds.into_iter().map(activity_text) {
            if !texts.iter().any(|known| known == text) {
                texts.push(text.to_owned());
            }
        }
        texts
    });
    let mut tx = app.db.begin().await?;
    let row = sqlx::query(
        "WITH asked AS (
           SELECT $2::text IS NOT NULL OR $3 OR $5::text[] IS NOT NULL AS about_words,
             $7::boolean IS NOT NULL OR $8::text IS NOT NULL AS about_privacy
         ), found AS (
           SELECT p.id, asked.*, NOT about_words OR COALESCE(words_revision = $6, false) AS words,
             (COALESCE(NOT $7, true) OR searchable) AND ($8 IS NULL OR default_visibility = ANY($9))
               OR COALESCE(privacy_revision = $10, false) AS privacy
           FROM profiles p, asked WHERE p.id = $1 AND deletion_requested_at IS NULL FOR NO KEY UPDATE OF p
         ), changed AS (
           UPDATE profiles p SET display_name = COALESCE($2, display_name),
             bio = CASE WHEN $3 THEN $4 ELSE bio END,
             preferred_activities = COALESCE($5, preferred_activities),
             words_revision = words_revision + about_words::int,
             searchable = COALESCE($7, searchable),
             default_visibility = COALESCE($8, default_visibility),
             privacy_revision = privacy_revision + about_privacy::int, updated_at = now()
           FROM found WHERE p.id = found.id AND found.words AND found.privacy
           RETURNING p.*
         )
         SELECT found.words, found.privacy, changed.* FROM found LEFT JOIN changed USING (id)",
    )
    .bind(viewer)
    .bind(name)
    .bind(about.is_some())
    .bind(about.flatten())
    .bind(preferred)
    .bind(request.words_revision)
    .bind(request.searchable)
    .bind(request.default_visibility.map(visibility_text))
    .bind(request.default_visibility.map(not_widened_by))
    .bind(request.privacy_revision)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(ApiError::Unauthenticated)?;
    let (words, privacy): (bool, bool) = (row.try_get("words")?, row.try_get("privacy")?);
    if !(words && privacy) {
        // The row stays locked until the commit, so the checks above still hold.
        sqlx::query(
            "UPDATE profiles SET searchable = searchable AND COALESCE($2, true),
               default_visibility = CASE WHEN default_visibility = ANY($4) THEN $3 ELSE default_visibility END,
               privacy_revision = privacy_revision + 1, updated_at = now()
             WHERE id = $1 AND (NOT $2 OR $2 AND searchable OR default_visibility = ANY($4))",
        )
        .bind(viewer)
        .bind(request.searchable)
        .bind(request.default_visibility.map(visibility_text))
        .bind(request.default_visibility.map(not_widened_by))
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        return Err(ApiError::Outdated { words: !words, privacy: !privacy });
    }
    tx.commit().await?;
    Ok(Json(profile_from(&row)?))
}

async fn my_profile(db: &mut PgConnection, id: Uuid) -> Result<MyProfile, ApiError> {
    let row = sqlx::query(
        "SELECT id, username, display_name, bio, preferred_activities, avatar_version, searchable,
           default_visibility, words_revision, privacy_revision
         FROM profiles WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(db)
    .await?
    .ok_or(ApiError::NotFound)?;
    Ok(profile_from(&row)?)
}

fn profile_from(row: &PgRow) -> Result<MyProfile, sqlx::Error> {
    Ok(MyProfile {
        id: row.try_get("id")?,
        username: row.try_get("username")?,
        display_name: row.try_get("display_name")?,
        bio: row.try_get("bio")?,
        preferred_activities: activities(&row.try_get::<Vec<String>, _>("preferred_activities")?),
        avatar_version: row.try_get("avatar_version")?,
        searchable: row.try_get("searchable")?,
        default_visibility: visibility(row.try_get("default_visibility")?),
        words_revision: row.try_get("words_revision")?,
        privacy_revision: row.try_get("privacy_revision")?,
    })
}

// Picture

async fn set_avatar(
    State(app): State<App>,
    Member(viewer): Member,
    body: Result<Json<MediaIdBody>, JsonRejection>,
) -> Result<Json<MyProfile>, ApiError> {
    let store = app.store.as_ref().ok_or(ApiError::Unavailable)?;
    let Json(MediaIdBody { media_id }) = body?;
    let Some(source) = usable_media(&app, viewer, media_id).await? else {
        return already_set(&app, viewer, media_id).await;
    };
    let Some((square, turn)) = process(&app, store, &source, square_picture).await? else {
        // The same request arrived twice, and the first one has used up the picture.
        return already_set(&app, viewer, media_id).await;
    };
    let square = square.ok_or(NOT_READY)?;
    let key = format!("avatars/{}.jpg", Uuid::new_v4());
    // Saved first, so that the file is removed even if the server stops before the profile names it.
    let cleanup = Job::DeleteObject { key: key.clone(), only_if_unused: true };
    enqueue(&mut *app.db.acquire().await?, &cleanup, UNUSED_AFTER).await?;
    store.put(&key, "image/jpeg", square).await?;
    drop(turn);
    if !attach_avatar(&app, viewer, media_id, &key).await? {
        // The same request arrived twice, or a post took the picture in the meantime.
        return already_set(&app, viewer, media_id).await;
    }
    let mut db = app.db.acquire().await?;
    my_profile(&mut db, viewer).await.map(Json)
}

const NOT_READY: ApiError = ApiError::Invalid("mediaId", "notReady");

/// Missing, unfinished, used and other people's pictures all give the same answer.
async fn usable_media(app: &App, viewer: Uuid, media: Uuid) -> Result<Option<String>, ApiError> {
    Ok(sqlx::query_scalar(
        "SELECT object_key FROM post_media
         WHERE id = $1 AND owner_id = $2 AND status = 'READY' AND post_id IS NULL",
    )
    .bind(media)
    .bind(viewer)
    .fetch_optional(&app.db)
    .await?)
}

/// A repeated request finds that its picture was used up by the first one.
async fn already_set(app: &App, viewer: Uuid, media: Uuid) -> Result<Json<MyProfile>, ApiError> {
    let mut db = app.db.acquire().await?;
    let profile = my_profile(&mut db, viewer).await?;
    if profile.avatar_version == Some(media.to_string()) { Ok(Json(profile)) } else { Err(NOT_READY) }
}

/// Uses up the media row and replaces the picture. False when the media is no longer free.
async fn attach_avatar(app: &App, viewer: Uuid, media: Uuid, key: &str) -> Result<bool, ApiError> {
    let mut tx = app.db.begin().await?;
    let old = lock_avatar(&mut tx, viewer).await?;
    let source: Option<String> = sqlx::query_scalar(
        "DELETE FROM post_media WHERE id = $1 AND owner_id = $2 AND status = 'READY' AND post_id IS NULL
         RETURNING object_key",
    )
    .bind(media)
    .bind(viewer)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(source) = source else { return Ok(false) };
    save_avatar(&mut tx, viewer, Some((key, media))).await?;
    for key in [Some(source), old].into_iter().flatten() {
        enqueue(&mut tx, &Job::DeleteObject { key, only_if_unused: false }, Duration::ZERO).await?;
    }
    // Without the media row, nothing else would remember the original.
    forget_upload(&mut tx, media).await?;
    tx.commit().await?;
    Ok(true)
}

async fn remove_avatar(State(app): State<App>, Member(viewer): Member) -> Result<Json<MyProfile>, ApiError> {
    let mut tx = app.db.begin().await?;
    if let Some(key) = lock_avatar(&mut tx, viewer).await? {
        save_avatar(&mut tx, viewer, None).await?;
        enqueue(&mut tx, &Job::DeleteObject { key, only_if_unused: false }, Duration::ZERO).await?;
    }
    let profile = my_profile(&mut tx, viewer).await?;
    tx.commit().await?;
    Ok(Json(profile))
}

/// The key of the current picture. The lock keeps two changes from forgetting a file.
async fn lock_avatar(db: &mut PgConnection, viewer: Uuid) -> Result<Option<String>, ApiError> {
    let row: Option<Option<String>> = sqlx::query_scalar(
        "SELECT avatar_object_key FROM profiles WHERE id = $1 AND deletion_requested_at IS NULL
         FOR NO KEY UPDATE",
    )
    .bind(viewer)
    .fetch_optional(db)
    .await?;
    row.ok_or(ApiError::Unauthenticated)
}

async fn save_avatar(
    db: &mut PgConnection,
    viewer: Uuid,
    picture: Option<(&str, Uuid)>,
) -> Result<(), ApiError> {
    sqlx::query(
        "UPDATE profiles SET avatar_object_key = $2, avatar_version = $3, updated_at = now() WHERE id = $1",
    )
    .bind(viewer)
    .bind(picture.map(|(key, _)| key))
    .bind(picture.map(|(_, version)| version.to_string()))
    .execute(db)
    .await?;
    Ok(())
}

/// The middle of the picture. The stored file has no metadata, and none is added.
fn square_picture(bytes: &[u8]) -> Option<Vec<u8>> {
    let picture = ImageReader::with_format(Cursor::new(bytes), ImageFormat::Jpeg).decode().ok()?;
    let (width, height) = (picture.width(), picture.height());
    let side = width.min(height);
    // Cut first. `resize_to_fill` would make a narrow picture enormous before cutting it.
    let square = picture
        .crop_imm((width - side) / 2, (height - side) / 2, side, side)
        .resize_exact(AVATAR_SIDE, AVATAR_SIDE, FilterType::Triangle)
        .into_rgb8();
    let mut out = Vec::new();
    square.write_with_encoder(JpegEncoder::new_with_quality(&mut out, AVATAR_QUALITY)).ok()?;
    Some(out)
}

// Deleting

const DELETING: ApiError = ApiError::ConflictIn("account", "deleting");

async fn delete_content(
    State(app): State<App>,
    Member(viewer): Member,
    sign_in: SignIn,
) -> Result<StatusCode, ApiError> {
    sign_in.require_recent()?;
    let mut tx = app.db.begin().await?;
    remove_content(&mut tx, viewer, None).await?;
    enqueue(&mut tx, &Job::EraseContent(viewer), Duration::ZERO).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Hides the posts at once and leaves their files to the job. Groups and memberships stay. With `until`, a time in microseconds, newer
/// content stays.
pub(crate) async fn remove_content(
    db: &mut PgConnection,
    person: Uuid,
    until: Option<i64>,
) -> Result<(), ApiError> {
    for sql in [
        "UPDATE posts SET deleted_at = now(), updated_at = now() WHERE author_id = $1 AND deleted_at IS NULL
           AND ($2::bigint IS NULL OR extract(epoch FROM created_at) * 1000000 <= $2)",
        "DELETE FROM comments WHERE author_id = $1
           AND ($2::bigint IS NULL OR extract(epoch FROM created_at) * 1000000 <= $2)",
        "DELETE FROM reactions WHERE user_id = $1
           AND ($2::bigint IS NULL OR extract(epoch FROM created_at) * 1000000 <= $2)",
        "DELETE FROM challenges WHERE creator_id = $1
           AND ($2::bigint IS NULL OR extract(epoch FROM created_at) * 1000000 <= $2)",
        "DELETE FROM challenge_numbers WHERE user_id = $1
           AND ($2::bigint IS NULL OR extract(epoch FROM shared_at) * 1000000 <= $2)",
        "DELETE FROM event_answers WHERE user_id = $1
           AND ($2::bigint IS NULL OR extract(epoch FROM answered_at) * 1000000 <= $2)",
    ] {
        sqlx::query(sql).bind(person).bind(until).execute(&mut *db).await?;
    }
    events::delete_of(db, person, None, until).await?;
    Ok(())
}

async fn delete_account(State(app): State<App>, sign_in: SignIn) -> Result<StatusCode, ApiError> {
    let viewer = sign_in.person;
    app.limits.check(viewer, Limit::Write)?;
    let mut tx = app.db.begin().await?;
    lock_person(&mut tx, viewer).await?;
    // First, because the phone repeats the request when it did not hear the answer.
    if is_being_deleted(&mut tx, viewer).await? {
        return Ok(StatusCode::NO_CONTENT);
    }
    sign_in.require_recent()?;
    accept_deletion(&mut tx, viewer).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn accept_deletion(db: &mut PgConnection, person: Uuid) -> Result<(), ApiError> {
    mark_deleted(db, person).await?;
    enqueue(db, &Job::EraseAccount(person), Duration::ZERO).await
}

/// For the operator, after a request by email. Does the same as the person's own request. False when the
/// account is being deleted already.
pub async fn erase(db: &PgPool, person: Uuid) -> Result<bool, ApiError> {
    let mut tx = db.begin().await?;
    lock_person(&mut tx, person).await?;
    if is_being_deleted(&mut tx, person).await? {
        return Ok(false);
    }
    accept_deletion(&mut tx, person).await?;
    tx.commit().await?;
    Ok(true)
}

/// For the operator: the account with this Google address. The answer holds private text: never log it.
pub async fn find(db: &PgPool, admin: &AuthAdmin, address: &str) -> Result<String, Box<dyn Error>> {
    let mut found = admin.find_users(address.trim()).await?;
    let Some(person) = found.pop() else { return Ok("there is no account with this address".to_owned()) };
    if !found.is_empty() {
        return Err("several accounts have this address".into());
    }
    let name: Option<String> = sqlx::query_scalar("SELECT username FROM profiles WHERE id = $1")
        .bind(person)
        .fetch_optional(db)
        .await?;
    Ok(format!("user      {person}\nusername  {}", name.as_deref().unwrap_or("none, there is no profile")))
}

/// From here on the person is absent from every answer, and their own token is refused. Their groups end at once.
pub(crate) async fn mark_deleted(db: &mut PgConnection, person: Uuid) -> Result<(), ApiError> {
    sqlx::query(
        "UPDATE profiles SET deletion_requested_at = now(), updated_at = now()
         WHERE id = $1 AND deletion_requested_at IS NULL",
    )
    .bind(person)
    .execute(&mut *db)
    .await?;
    groups::leave_all(db, person).await
}

/// One at a time for creating a profile and asking for deletion, also while there is no row to lock.
pub(crate) async fn lock_person(db: &mut PgConnection, person: Uuid) -> Result<(), ApiError> {
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1::text, 0))")
        .bind(person)
        .execute(db)
        .await?;
    Ok(())
}

/// The job also counts, because a person may ask for deletion before they have a profile.
pub(crate) async fn is_being_deleted(db: &mut PgConnection, person: Uuid) -> Result<bool, ApiError> {
    Ok(sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM profiles WHERE id = $1 AND deletion_requested_at IS NOT NULL)
             OR EXISTS (SELECT 1 FROM jobs WHERE kind = 'ERASE_ACCOUNT' AND payload->>'id' = $1::text)",
    )
    .bind(person)
    .fetch_one(db)
    .await?)
}
