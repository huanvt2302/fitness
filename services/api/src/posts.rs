//! Posts and the feed.

use std::{ops::RangeInclusive, time::Duration};

use axum::{
    Json, Router,
    extract::{
        Query, State,
        rejection::{JsonRejection, QueryRejection},
    },
    http::StatusCode,
    routing::{get, post, put},
};
use fitness_contracts::{
    GroupRef, Page, Post, PostVisibility,
    rest::{CreatePostBody, UpdatePostBody},
};
use fitness_domain::social::caption;
use serde::{Deserialize, de::DeserializeOwned};
use sqlx::{AssertSqlSafe, PgConnection, PgPool, Row, postgres::PgRow};
use uuid::Uuid;

use crate::{
    App,
    error::ApiError,
    groups::{hold_membership, others},
    interactions::{COMMENT_SHOWN, WRITER_SHOWN},
    jobs::{Job, enqueue},
    limits::Limit,
    notifications::{Kind, notify},
    shared::{
        CARD, Cursor, MAX_PAGE_SIZE, Member, PAGE_SIZE, Path, card, is_visible, not_widened_by, visibility,
        visibility_text,
    },
};

/// The years 1970 to 9999. PostgreSQL would answer other times in a made-up cursor with an error.
pub const CURSOR_MICROS: RangeInclusive<i64> = 0..=253_402_300_799_999_999;

pub fn routes() -> Router<App> {
    Router::new()
        .route("/feed", get(feed))
        .route("/users/{id}/posts", get(by_person))
        .route("/posts", post(create))
        .route("/posts/{id}", get(read).patch(update).delete(delete))
        .route("/posts/{id}/hidden", put(hide).delete(unhide))
}

#[derive(Deserialize)]
pub struct PageQuery {
    cursor: Option<String>,
    limit: Option<i64>,
}

/// Which part of a list to read. Queries ask for one item more than `limit`, to learn if another page exists.
pub struct Window {
    pub micros: Option<i64>,
    pub id: Option<Uuid>,
    pub limit: i64,
}

impl Window {
    pub fn new(query: Result<Query<PageQuery>, QueryRejection>) -> Result<Self, ApiError> {
        let Query(query) = query.map_err(|_| ApiError::Malformed)?;
        let start = Cursor::decode(query.cursor.as_deref())?;
        if start.is_some_and(|start| !CURSOR_MICROS.contains(&start.micros)) {
            return Err(ApiError::Malformed);
        }
        Ok(Self {
            micros: start.map(|start| start.micros),
            id: start.map(|start| start.id),
            limit: query.limit.unwrap_or(PAGE_SIZE).clamp(1, MAX_PAGE_SIZE),
        })
    }

    /// Removes the extra item and answers where the next page starts.
    pub fn cut<T>(&self, items: &mut Vec<T>, position: impl Fn(&T) -> Cursor) -> Option<String> {
        let limit = usize::try_from(self.limit).unwrap_or(usize::MAX);
        if items.len() <= limit {
            return None;
        }
        items.truncate(limit);
        items.last().map(|last| position(last).encode())
    }
}

/// Finds the newest posts of the viewer and their friends, or of one of them.
///
/// It reads a few posts of each person from `posts_author_idx`, so posts of strangers cost nothing. Its
/// conditions only skip work: [`assemble`] asks `can_view_post` about every post that it returns.
pub const NEWEST: &str = "
    WITH people AS (
      SELECT $1::uuid AS id, true AS own, true AS is_close
      UNION ALL
      SELECT a.id, false,
        EXISTS (SELECT 1 FROM close_friends c WHERE c.owner_id = a.id AND c.member_id = $1)
      FROM friendships f
      JOIN profiles a ON a.id = CASE WHEN f.user_low = $1 THEN f.user_high ELSE f.user_low END
      WHERE f.status = 'ACCEPTED' AND (f.user_low = $1 OR f.user_high = $1)
        AND a.deletion_requested_at IS NULL AND NOT is_blocked($1, a.id)
    )
    SELECT found.id, (extract(epoch FROM found.published_at) * 1000000)::bigint AS micros
    FROM people CROSS JOIN LATERAL (
      SELECT p.id, p.published_at FROM posts p
      WHERE p.author_id = people.id
        AND (p.published_at, p.id) < (
          COALESCE(timestamptz 'epoch' + $2::bigint * interval '1 microsecond', 'infinity'),
          COALESCE($3::uuid, 'ffffffff-ffff-ffff-ffff-ffffffffffff'))
        AND p.deleted_at IS NULL AND p.removed_by_moderation_at IS NULL
        AND (people.own OR p.visibility = 'FRIENDS'
          OR (people.is_close AND p.visibility = 'CLOSE_FRIENDS'))
        AND ($5::uuid IS NOT NULL OR NOT EXISTS (
          SELECT 1 FROM hidden_posts h WHERE h.user_id = $1 AND h.post_id = p.id))
      ORDER BY p.published_at DESC, p.id DESC LIMIT $4
    ) found
    WHERE $5::uuid IS NULL OR people.id = $5
    ORDER BY found.published_at DESC, found.id DESC LIMIT $4";

/// The feed, or the posts of one person. Hidden posts are left out of the feed only.
async fn page(
    db: &PgPool,
    viewer: Uuid,
    person: Option<Uuid>,
    window: &Window,
) -> Result<Page<Post>, ApiError> {
    let rows: Vec<(Uuid, i64)> = sqlx::query_as(NEWEST)
        .bind(viewer)
        .bind(window.micros)
        .bind(window.id)
        .bind(window.limit + 1)
        .bind(person)
        .fetch_all(db)
        .await?;
    let mut found: Vec<Cursor> = rows.into_iter().map(|(id, micros)| Cursor { micros, id }).collect();
    let next_cursor = window.cut(&mut found, |place| *place);
    let ids: Vec<Uuid> = found.iter().map(|place| place.id).collect();
    Ok(Page { items: assemble(db, viewer, &ids).await?, next_cursor })
}

/// Makes the posts as `viewer` may see them, in the given order. Leaves out what they may not see. The audience
/// `SELECTED_GROUP` is never named, because an app from before groups could not read the answer. See
/// `Post::name_group_audience`.
pub async fn assemble(db: &PgPool, viewer: Uuid, ids: &[Uuid]) -> Result<Vec<Post>, ApiError> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let sql = format!(
        "SELECT p.id, {CARD}, p.caption,
           CASE WHEN p.author_id = $1 AND p.visibility <> 'SELECTED_GROUP' THEN p.visibility END AS visibility,
           g.id AS group_id, g.name AS group_name,
           CASE WHEN p.author_id = $1 THEN p.words_revision END AS words_revision,
           CASE WHEN p.author_id = $1 THEN p.privacy_revision END AS privacy_revision,
           (extract(epoch FROM p.published_at) * 1000000)::bigint AS micros,
           (SELECT json_agg(json_build_object('mediaId', m.id, 'width', m.width, 'height', m.height)
              ORDER BY m.position)::text
            FROM post_media m WHERE m.post_id = p.id AND m.status = 'READY') AS media,
           (SELECT json_agg(json_build_object('kind', kind, 'count', count)
              ORDER BY array_position(ARRAY['CHEER','STRONG','FIRE','HEART'], kind))::text
            FROM (SELECT r.kind, count(*) FROM reactions r JOIN profiles u ON u.id = r.user_id
                  WHERE r.post_id = p.id AND {WRITER_SHOWN} GROUP BY r.kind) counts) AS reactions,
           (SELECT to_json(r.kind)::text FROM reactions r
            WHERE r.post_id = p.id AND r.user_id = $1) AS my_reaction,
           (SELECT count(*) FROM comments c JOIN profiles u ON u.id = c.author_id
            WHERE c.post_id = p.id AND {COMMENT_SHOWN}) AS comment_count
         FROM unnest($2::uuid[]) WITH ORDINALITY AS wanted (id, place)
         JOIN posts p ON p.id = wanted.id
         JOIN profiles u ON u.id = p.author_id
         LEFT JOIN groups g ON g.id = p.group_id AND is_group_member(g.id, $1)
         WHERE can_view_post($1, p.id)
         ORDER BY wanted.place"
    );
    let rows = sqlx::query(AssertSqlSafe(sql)).bind(viewer).bind(ids).fetch_all(db).await?;
    Ok(rows.iter().map(from_row).collect::<Result<_, _>>()?)
}

fn from_row(row: &PgRow) -> Result<Post, sqlx::Error> {
    let micros: i64 = row.try_get("micros")?;
    let group: Option<Uuid> = row.try_get("group_id")?;
    let group_name = row.try_get("group_name")?;
    Ok(Post {
        id: row.try_get("id")?,
        author: card(row)?,
        caption: row.try_get("caption")?,
        visibility: row.try_get::<Option<&str>, _>("visibility")?.map(visibility),
        words_revision: row.try_get("words_revision")?,
        privacy_revision: row.try_get("privacy_revision")?,
        media: json(row, "media")?,
        published_at_ms: micros / 1000,
        reactions: json(row, "reactions")?,
        my_reaction: json(row, "my_reaction")?,
        comment_count: row.try_get("comment_count")?,
        group: group.map(|id| GroupRef { id, name: group_name }),
    })
}

/// Reads a column of JSON text. No value gives the empty one.
fn json<T: DeserializeOwned + Default>(row: &PgRow, column: &str) -> Result<T, sqlx::Error> {
    let Some(text) = row.try_get::<Option<&str>, _>(column)? else { return Ok(T::default()) };
    serde_json::from_str(text).map_err(|error| sqlx::Error::Decode(error.into()))
}

/// One post, or the same answer for a missing and a forbidden one.
pub async fn one(db: &PgPool, viewer: Uuid, id: Uuid) -> Result<Post, ApiError> {
    assemble(db, viewer, &[id]).await?.pop().ok_or(ApiError::NotFound)
}

/// The author of a post that `viewer` can see.
pub async fn visible_author(db: &PgPool, viewer: Uuid, id: Uuid) -> Result<Uuid, ApiError> {
    sqlx::query_scalar("SELECT author_id FROM posts WHERE id = $2 AND can_view_post($1, $2)")
        .bind(viewer)
        .bind(id)
        .fetch_optional(db)
        .await?
        .ok_or(ApiError::NotFound)
}

async fn feed(
    State(app): State<App>,
    Member(viewer): Member,
    query: Result<Query<PageQuery>, QueryRejection>,
) -> Result<Json<Page<Post>>, ApiError> {
    Ok(Json(page(&app.db, viewer, None, &Window::new(query)?).await?))
}

async fn by_person(
    State(app): State<App>,
    Member(viewer): Member,
    Path(person): Path<Uuid>,
    query: Result<Query<PageQuery>, QueryRejection>,
) -> Result<Json<Page<Post>>, ApiError> {
    let window = Window::new(query)?;
    if !is_visible(&app.db, viewer, person).await? {
        return Err(ApiError::NotFound);
    }
    Ok(Json(page(&app.db, viewer, Some(person), &window).await?))
}

async fn read(
    State(app): State<App>,
    Member(viewer): Member,
    Path(id): Path<Uuid>,
) -> Result<Json<Post>, ApiError> {
    Ok(Json(one(&app.db, viewer, id).await?))
}

async fn create(
    State(app): State<App>,
    Member(viewer): Member,
    body: Result<Json<CreatePostBody>, JsonRejection>,
) -> Result<(StatusCode, Json<Post>), ApiError> {
    app.limits.check(viewer, Limit::Post)?;
    let Json(mut body) = body?;
    let &[media] = body.media_ids.as_slice() else {
        return Err(ApiError::Invalid("mediaIds", "count"));
    };
    match (body.visibility, body.group_id) {
        (Some(PostVisibility::SelectedGroup), None) => return Err(ApiError::Invalid("groupId", "required")),
        (Some(PostVisibility::SelectedGroup), Some(_)) | (_, None) => {}
        _ => return Err(ApiError::Invalid("groupId", "invalid")),
    }
    body.caption = body.caption.as_deref().map(caption).transpose()?.flatten();
    store(&app.db, viewer, media, &body).await?;
    Ok((StatusCode::CREATED, Json(one(&app.db, viewer, body.id).await?)))
}

/// Stores the post, or leaves the first one as it is when the author repeats the request.
async fn store(db: &PgPool, author: Uuid, media: Uuid, body: &CreatePostBody) -> Result<(), ApiError> {
    let mut tx = db.begin().await?;
    // A second request with the same ID waits here until the first one has finished.
    let created = sqlx::query(
        "INSERT INTO posts (id, author_id, caption, visibility, group_id) VALUES ($1, $2, $3, $4, $5)
         ON CONFLICT (id) DO NOTHING",
    )
    .bind(body.id)
    .bind(author)
    .bind(&body.caption)
    .bind(visibility_text(body.visibility.unwrap_or(PostVisibility::OnlyMe)))
    .bind(body.group_id)
    .execute(&mut *tx)
    .await?
    .rows_affected()
        == 1;
    let own: bool = sqlx::query_scalar("SELECT author_id = $2 FROM posts WHERE id = $1")
        .bind(body.id)
        .bind(author)
        .fetch_one(&mut *tx)
        .await?;
    if own && !created {
        return Ok(());
    }
    if let Some(group) = body.group_id {
        hold_membership(&mut tx, author, group).await?;
    }
    let attached = sqlx::query(
        "UPDATE post_media SET post_id = $1, updated_at = now()
         WHERE id = $2 AND owner_id = $3 AND status = 'READY' AND post_id IS NULL",
    )
    .bind(body.id)
    .bind(media)
    .bind(author)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if attached == 0 {
        return Err(ApiError::Invalid("mediaIds", "notReady"));
    }
    // Checked last, so that this answer says nothing about IDs to someone without a picture to publish.
    // Leaving without a commit takes the picture back.
    if !own {
        return Err(ApiError::Conflict);
    }
    if let Some(group) = body.group_id {
        let recipients = others(&mut tx, group, author).await?;
        notify(&mut tx, Kind::GroupPost, author, group, &recipients).await?;
    }
    tx.commit().await?;
    Ok(())
}

/// One statement checks both parts and saves the whole change or refuses it. Every accepted audience raises the privacy
/// revision, also without a change of value, so that every older wider choice on its way is refused from then on.
/// A refusal still saves an audience that is not wider than the stored one, because the app can stop before it sends
/// that alone. The same audience counts too, as a choice that no older wider one may replace.
async fn update(
    State(app): State<App>,
    Member(viewer): Member,
    Path(id): Path<Uuid>,
    body: Result<Json<UpdatePostBody>, JsonRejection>,
) -> Result<Json<Post>, ApiError> {
    let Json(body) = body?;
    let new_caption = body.caption.as_deref().map(caption).transpose()?;
    let mut tx = app.db.begin().await?;
    if let Some(to) = body.visibility {
        check_audience(&mut tx, viewer, id, to).await?;
    }
    let checked: Option<(bool, bool)> = sqlx::query_as(
        "WITH found AS (
           SELECT id, NOT $3 OR COALESCE(words_revision = $5, false) AS words,
             $6::text IS NULL OR visibility = ANY($7) OR COALESCE(privacy_revision = $8, false) AS privacy
           FROM posts WHERE id = $2 AND author_id = $1 AND can_view_post($1, $2) FOR NO KEY UPDATE
         ), changed AS (
           UPDATE posts p SET caption = CASE WHEN $3 THEN $4 ELSE caption END,
             words_revision = words_revision + $3::int,
             visibility = COALESCE($6, visibility),
             privacy_revision = privacy_revision + ($6 IS NOT NULL)::int, updated_at = now()
           FROM found WHERE p.id = found.id AND found.words AND found.privacy
         )
         SELECT words, privacy FROM found",
    )
    .bind(viewer)
    .bind(id)
    .bind(new_caption.is_some())
    .bind(new_caption.flatten())
    .bind(body.words_revision)
    .bind(body.visibility.map(visibility_text))
    .bind(body.visibility.map(not_widened_by))
    .bind(body.privacy_revision)
    .fetch_optional(&mut *tx)
    .await?;
    // The row stays locked until the commit, so the checks above still hold.
    if let (Some((false, _) | (_, false)), Some(to)) = (checked, body.visibility) {
        sqlx::query(
            "UPDATE posts SET visibility = $2, privacy_revision = privacy_revision + 1, updated_at = now()
             WHERE id = $1 AND visibility = ANY($3)",
        )
        .bind(id)
        .bind(visibility_text(to))
        .bind(not_widened_by(to))
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    match checked {
        Some((true, true)) => Ok(Json(one(&app.db, viewer, id).await?)),
        Some((words, privacy)) => Err(ApiError::Outdated { words: !words, privacy: !privacy }),
        None => Err(refusal(&app.db, viewer, id).await),
    }
}

/// A post made for a group can only be for that group or for its author, and any other post never for a group (J3).
/// The group of a post never changes, so this needs no lock on the post.
async fn check_audience(
    db: &mut PgConnection,
    viewer: Uuid,
    id: Uuid,
    to: PostVisibility,
) -> Result<(), ApiError> {
    let group: Option<Option<Uuid>> = sqlx::query_scalar(
        "SELECT group_id FROM posts WHERE id = $2 AND author_id = $1 AND can_view_post($1, $2)",
    )
    .bind(viewer)
    .bind(id)
    .fetch_optional(&mut *db)
    .await?;
    match (group, to) {
        // Someone else's, or not there. The caller answers that.
        (None, _) | (Some(_), PostVisibility::OnlyMe) => Ok(()),
        (Some(Some(group)), PostVisibility::SelectedGroup) => hold_membership(db, viewer, group).await,
        (Some(None), PostVisibility::Friends | PostVisibility::CloseFriends) => Ok(()),
        _ => Err(ApiError::Invalid("visibility", "groupFixed")),
    }
}

async fn delete(
    State(app): State<App>,
    Member(viewer): Member,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    let mut tx = app.db.begin().await?;
    let deleted = sqlx::query(
        "UPDATE posts SET deleted_at = now(), updated_at = now()
         WHERE id = $2 AND author_id = $1 AND deleted_at IS NULL AND removed_by_moderation_at IS NULL",
    )
    .bind(viewer)
    .bind(id)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if deleted == 0 {
        drop(tx);
        return Err(refusal(&app.db, viewer, id).await);
    }
    enqueue(&mut tx, &Job::ErasePost(id), Duration::ZERO).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Why someone could not change a post: they see it but did not write it, or it does not exist for them.
async fn refusal(db: &PgPool, viewer: Uuid, id: Uuid) -> ApiError {
    match visible_author(db, viewer, id).await {
        Ok(_) => ApiError::Forbidden,
        Err(error) => error,
    }
}

/// One's own posts cannot be hidden, and so not shown again either.
async fn not_own(db: &PgPool, viewer: Uuid, id: Uuid) -> Result<(), ApiError> {
    if visible_author(db, viewer, id).await? == viewer { Err(ApiError::Conflict) } else { Ok(()) }
}

async fn hide(
    State(app): State<App>,
    Member(viewer): Member,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    not_own(&app.db, viewer, id).await?;
    sqlx::query("INSERT INTO hidden_posts (user_id, post_id) VALUES ($1, $2) ON CONFLICT DO NOTHING")
        .bind(viewer)
        .bind(id)
        .execute(&app.db)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn unhide(
    State(app): State<App>,
    Member(viewer): Member,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    not_own(&app.db, viewer, id).await?;
    sqlx::query("DELETE FROM hidden_posts WHERE user_id = $1 AND post_id = $2")
        .bind(viewer)
        .bind(id)
        .execute(&app.db)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}
