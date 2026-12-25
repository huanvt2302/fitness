//! Comments and reactions.

use std::time::Duration;

use axum::{
    Json, Router,
    extract::{
        Query, State,
        rejection::{JsonRejection, QueryRejection},
    },
    http::StatusCode,
    routing::{delete, get, put},
};
use fitness_contracts::{
    Comment, Page, Post, ReactionKind,
    rest::{CreateCommentBody, ReactionBody},
};
use sqlx::{AssertSqlSafe, PgConnection, PgPool, Row, postgres::PgRow};
use uuid::Uuid;

use crate::{
    App,
    error::ApiError,
    jobs::{Job, enqueue},
    limits::Limit,
    notifications::{Kind, notify},
    posts::{PageQuery, Window, one, visible_author},
    shared::{CARD, Cursor, Member, Path, card},
};

macro_rules! writer_shown {
    () => {
        "u.deletion_requested_at IS NULL AND NOT is_blocked($1, u.id) AND NOT is_blocked(p.author_id, u.id)
         AND (p.group_id IS NULL OR u.id = $1 OR (is_group_member(p.group_id, $1)
           AND (u.id = p.author_id OR is_group_member(p.group_id, u.id))))"
    };
}
/// Leaves out reactions of people being deleted, and of people in a block with the viewer (`$1`) or with the
/// author of the post (`p`). Below a post for a group, also of people who are not in it now. Someone who has left it
/// sees only their own words. The writer's profile has the alias `u`.
pub const WRITER_SHOWN: &str = writer_shown!();

/// The same rule for a comment `c`. Whether the viewer can see the post is a separate question.
pub const COMMENT_SHOWN: &str = concat!("c.removed_by_moderation_at IS NULL AND ", writer_shown!());

pub fn routes() -> Router<App> {
    Router::new()
        .route("/posts/{id}/reaction", put(react).delete(take_back))
        .route("/posts/{id}/comments", get(list).post(create))
        .route("/comments/{id}", delete(remove))
}

fn reaction_text(kind: ReactionKind) -> &'static str {
    match kind {
        ReactionKind::Cheer => "CHEER",
        ReactionKind::Strong => "STRONG",
        ReactionKind::Fire => "FIRE",
        ReactionKind::Heart => "HEART",
    }
}

async fn react(
    State(app): State<App>,
    Member(viewer): Member,
    Path(post): Path<Uuid>,
    body: Result<Json<ReactionBody>, JsonRejection>,
) -> Result<Json<Post>, ApiError> {
    let Json(body) = body?;
    let mut tx = app.db.begin().await?;
    // `xmax` is 0 for a new row.
    let is_first: Option<bool> = sqlx::query_scalar(
        "INSERT INTO reactions (post_id, user_id, kind)
         SELECT p.id, $1, $3 FROM posts p WHERE p.id = $2 AND can_view_post($1, p.id)
         ON CONFLICT (post_id, user_id) DO UPDATE SET kind = excluded.kind RETURNING xmax = 0",
    )
    .bind(viewer)
    .bind(post)
    .bind(reaction_text(body.kind))
    .fetch_optional(&mut *tx)
    .await?;
    if is_first == Some(true) {
        tell_author(&mut tx, Kind::PostReaction, viewer, post).await?;
    }
    tx.commit().await?;
    // Answers 404 when the person cannot see the post. Nothing was stored then.
    Ok(Json(one(&app.db, viewer, post).await?))
}

async fn tell_author(db: &mut PgConnection, kind: Kind, viewer: Uuid, post: Uuid) -> Result<(), ApiError> {
    let author: Uuid = sqlx::query_scalar("SELECT author_id FROM posts WHERE id = $1")
        .bind(post)
        .fetch_one(&mut *db)
        .await?;
    notify(db, kind, viewer, post, &[author]).await
}

async fn take_back(
    State(app): State<App>,
    Member(viewer): Member,
    Path(post): Path<Uuid>,
) -> Result<Json<Post>, ApiError> {
    sqlx::query("DELETE FROM reactions WHERE user_id = $1 AND post_id = $2 AND can_view_post($1, $2)")
        .bind(viewer)
        .bind(post)
        .execute(&app.db)
        .await?;
    Ok(Json(one(&app.db, viewer, post).await?))
}

/// The start of every query that returns comments. `$1` is the viewer.
fn select_comments() -> String {
    format!(
        "SELECT c.id, {CARD}, c.body, (extract(epoch FROM c.created_at) * 1000000)::bigint AS micros,
           (c.author_id = $1 OR p.author_id = $1) AS can_delete
         FROM comments c JOIN posts p ON p.id = c.post_id JOIN profiles u ON u.id = c.author_id
         WHERE {COMMENT_SHOWN}"
    )
}

/// The comment and its exact time in microseconds.
fn from_row(row: &PgRow) -> Result<(Comment, i64), sqlx::Error> {
    let micros: i64 = row.try_get("micros")?;
    let comment = Comment {
        id: row.try_get("id")?,
        author: card(row)?,
        body: row.try_get("body")?,
        created_at_ms: micros / 1000,
        can_delete: row.try_get("can_delete")?,
    };
    Ok((comment, micros))
}

async fn list(
    State(app): State<App>,
    Member(viewer): Member,
    Path(post): Path<Uuid>,
    query: Result<Query<PageQuery>, QueryRejection>,
) -> Result<Json<Page<Comment>>, ApiError> {
    let window = Window::new(query)?;
    visible_author(&app.db, viewer, post).await?;
    let sql = format!(
        "{} AND c.post_id = $2 AND (c.created_at, c.id) > (
           COALESCE(timestamptz 'epoch' + $3::bigint * interval '1 microsecond', '-infinity'),
           COALESCE($4::uuid, '00000000-0000-0000-0000-000000000000'))
         ORDER BY c.created_at, c.id LIMIT $5",
        select_comments()
    );
    let rows = sqlx::query(AssertSqlSafe(sql))
        .bind(viewer)
        .bind(post)
        .bind(window.micros)
        .bind(window.id)
        .bind(window.limit + 1)
        .fetch_all(&app.db)
        .await?;
    let mut found = rows.iter().map(from_row).collect::<Result<Vec<_>, _>>()?;
    let next_cursor = window.cut(&mut found, |(comment, micros)| Cursor { micros: *micros, id: comment.id });
    Ok(Json(Page { items: found.into_iter().map(|(comment, _)| comment).collect(), next_cursor }))
}

async fn create(
    State(app): State<App>,
    Member(viewer): Member,
    Path(post): Path<Uuid>,
    body: Result<Json<CreateCommentBody>, JsonRejection>,
) -> Result<(StatusCode, Json<Comment>), ApiError> {
    app.limits.check(viewer, Limit::Comment)?;
    let Json(body) = body?;
    let text = fitness_domain::social::comment(&body.body)?;
    let mut tx = app.db.begin().await?;
    let stored = sqlx::query(
        "INSERT INTO comments (id, post_id, author_id, body)
         SELECT $3, p.id, $1, $4 FROM posts p WHERE p.id = $2 AND can_view_post($1, p.id)
         ON CONFLICT (id) DO NOTHING",
    )
    .bind(viewer)
    .bind(post)
    .bind(body.id)
    .bind(text)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if stored > 0 {
        tell_author(&mut tx, Kind::PostComment, viewer, post).await?;
    }
    tx.commit().await?;
    if stored == 0 {
        check_repeat(&app.db, viewer, post, body.id).await?;
    }
    let row = sqlx::query(AssertSqlSafe(format!("{} AND c.id = $2", select_comments())))
        .bind(viewer)
        .bind(body.id)
        .fetch_optional(&app.db)
        .await?
        .ok_or(ApiError::NotFound)?;
    Ok((StatusCode::CREATED, Json(from_row(&row)?.0)))
}

/// Nothing was stored: the post cannot be seen, or the ID exists. Only the same request may use it again.
async fn check_repeat(db: &PgPool, viewer: Uuid, post: Uuid, id: Uuid) -> Result<(), ApiError> {
    visible_author(db, viewer, post).await?;
    let same: Option<bool> =
        sqlx::query_scalar("SELECT author_id = $2 AND post_id = $3 FROM comments WHERE id = $1")
            .bind(id)
            .bind(viewer)
            .bind(post)
            .fetch_optional(db)
            .await?;
    if same == Some(false) { Err(ApiError::Conflict) } else { Ok(()) }
}

/// Writers may delete their own comments even after they lost access to the post.
async fn remove(
    State(app): State<App>,
    Member(viewer): Member,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    let mut tx = app.db.begin().await?;
    let deleted = sqlx::query(
        "DELETE FROM comments c USING posts p WHERE c.id = $2 AND p.id = c.post_id
         AND (c.author_id = $1 OR (p.author_id = $1 AND can_view_post($1, p.id)))",
    )
    .bind(viewer)
    .bind(id)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if deleted > 0 {
        enqueue(&mut tx, &Job::EraseComment(id), Duration::ZERO).await?;
        tx.commit().await?;
        return Ok(StatusCode::NO_CONTENT);
    }
    drop(tx);
    visible_writer(&app.db, viewer, id).await?;
    Err(ApiError::Forbidden)
}

/// The writer of a comment that `viewer` can see on a post that they can see.
pub async fn visible_writer(db: &PgPool, viewer: Uuid, comment: Uuid) -> Result<Uuid, ApiError> {
    let sql = format!(
        "SELECT c.author_id FROM comments c
         JOIN posts p ON p.id = c.post_id JOIN profiles u ON u.id = c.author_id
         WHERE c.id = $2 AND can_view_post($1, p.id) AND {COMMENT_SHOWN}"
    );
    sqlx::query_scalar(AssertSqlSafe(sql))
        .bind(viewer)
        .bind(comment)
        .fetch_optional(db)
        .await?
        .ok_or(ApiError::NotFound)
}
