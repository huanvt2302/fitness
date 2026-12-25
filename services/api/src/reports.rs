//! Reports about people, posts, comments and what is in groups, and the commands that handle them.

use std::{error::Error, fmt::Write as _, io::Write as _, time::Duration};

use axum::{
    Json, Router,
    extract::{State, rejection::JsonRejection},
    http::StatusCode,
    routing::post,
};
use fitness_contracts::{ReportReason, ReportRequest, ReportTarget};
use fitness_domain::social::report_details;
use sqlx::{PgConnection, PgPool, Row};
use uuid::Uuid;

use crate::{
    App,
    error::ApiError,
    interactions::visible_writer,
    jobs::{Job, enqueue},
    limits::Limit,
    media::LINK_VALID,
    posts::visible_author,
    shared::Member,
};

/// The operator can look at a removed post again during this time.
const KEEP_REMOVED: Duration = Duration::from_secs(14 * 24 * 60 * 60);
const USAGE: &str =
    "use: reports | reports <report> --link | resolve <report> dismiss | resolve <report> remove";
const GONE: &str = "the content is no longer available, so this report can only be dismissed";

pub fn routes() -> Router<App> {
    Router::new().route("/reports", post(create))
}

fn target_text(kind: ReportTarget) -> &'static str {
    match kind {
        ReportTarget::User => "USER",
        ReportTarget::Post => "POST",
        ReportTarget::Comment => "COMMENT",
        ReportTarget::Group => "GROUP",
        ReportTarget::Challenge => "CHALLENGE",
        ReportTarget::Event => "EVENT",
    }
}

fn reason_text(reason: ReportReason) -> &'static str {
    match reason {
        ReportReason::Harassment => "HARASSMENT",
        ReportReason::Sexual => "SEXUAL",
        ReportReason::Violence => "VIOLENCE",
        ReportReason::SelfHarm => "SELF_HARM",
        ReportReason::Spam => "SPAM",
        ReportReason::Privacy => "PRIVACY",
        ReportReason::Other => "OTHER",
    }
}

async fn create(
    State(app): State<App>,
    Member(viewer): Member,
    body: Result<Json<ReportRequest>, JsonRejection>,
) -> Result<StatusCode, ApiError> {
    app.limits.check(viewer, Limit::Report)?;
    let Json(body) = body?;
    let details = body.details.as_deref().map(report_details).transpose()?.flatten();
    let responsible = match body.target_kind {
        ReportTarget::User => body.target_id,
        ReportTarget::Post => visible_author(&app.db, viewer, body.target_id).await?,
        ReportTarget::Comment => visible_writer(&app.db, viewer, body.target_id).await?,
        ReportTarget::Group | ReportTarget::Challenge | ReportTarget::Event => {
            visible_maker(&app.db, viewer, body.target_kind, body.target_id).await?
        }
    };
    if responsible == viewer {
        return Err(ApiError::Conflict);
    }
    // A person is reported even when a block hides them. The answer never says whether the profile exists.
    sqlx::query(
        "INSERT INTO content_reports (reporter_id, target_kind, target_id, reason, details)
         SELECT $1, $2, $3, $4, $5
         WHERE $2 <> 'USER' OR EXISTS (SELECT 1 FROM profiles WHERE id = $3)
         ON CONFLICT (reporter_id, target_kind, target_id) DO UPDATE
           SET status = 'OPEN', resolved_at = NULL, created_at = now(),
             reason = excluded.reason, details = excluded.details
           WHERE content_reports.status <> 'OPEN'",
    )
    .bind(viewer)
    .bind(target_text(body.target_kind))
    .bind(body.target_id)
    .bind(reason_text(body.reason))
    .bind(details)
    .execute(&app.db)
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Who made a group, challenge or event that `viewer` can see. A group's name can be seen with an invitation too.
async fn visible_maker(db: &PgPool, viewer: Uuid, kind: ReportTarget, id: Uuid) -> Result<Uuid, ApiError> {
    let sql = match kind {
        ReportTarget::Group => {
            "SELECT g.owner_id FROM groups g JOIN group_members m ON m.group_id = g.id
             WHERE g.id = $2 AND m.user_id = $1 AND m.withdrawn_at IS NULL AND NOT is_blocked($1, g.owner_id)"
        }
        ReportTarget::Challenge => {
            "SELECT creator_id FROM challenges WHERE id = $2 AND can_view_in_group($1, group_id, creator_id)"
        }
        _ => {
            "SELECT creator_id FROM group_events WHERE id = $2 AND can_view_in_group($1, group_id, creator_id)"
        }
    };
    sqlx::query_scalar(sql).bind(viewer).bind(id).fetch_optional(db).await?.ok_or(ApiError::NotFound)
}

/// The operator's commands. `args[0]` is `reports` or `resolve`.
pub async fn cli(app: &App, args: &[String]) -> Result<(), Box<dyn Error>> {
    let text = run(app, args).await?;
    writeln!(std::io::stdout().lock(), "{}", text.trim_end())?;
    Ok(())
}

/// Does the work of [`cli`] and returns the text for the operator. It holds private text: never log it.
pub async fn run(app: &App, args: &[String]) -> Result<String, Box<dyn Error>> {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args[..] {
        ["reports"] => Ok(list(&app.db).await?),
        ["reports", id, "--link"] => picture_link(app, report_id(id)?).await,
        ["resolve", id, "dismiss"] => dismiss(&app.db, report_id(id)?).await,
        ["resolve", id, "remove"] => remove(&app.db, report_id(id)?).await,
        _ => Err(USAGE.into()),
    }
}

fn report_id(text: &str) -> Result<Uuid, Box<dyn Error>> {
    text.parse().map_err(|_| "this is not a report ID".into())
}

/// Names the target but never the reporter.
async fn list(db: &PgPool) -> Result<String, Box<dyn Error>> {
    let rows = sqlx::query(
        "SELECT r.id, r.target_kind, r.target_id, r.reason, r.details,
           to_char(r.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD HH24:MI') AS reported_at,
           COALESCE(p.id, c.id, u.id, g.id, h.id, e.id) IS NOT NULL AS available,
           COALESCE(p.caption, c.body, g.name, h.title, concat_ws(E'\\n', e.title, e.place, e.note,
             u.username, u.display_name, u.bio)) AS content,
           u.avatar_object_key IS NOT NULL OR EXISTS (
             SELECT 1 FROM post_media m WHERE m.post_id = p.id AND m.status = 'READY') AS has_picture
         FROM content_reports r
         LEFT JOIN posts p ON r.target_kind = 'POST' AND p.id = r.target_id
           AND p.deleted_at IS NULL AND p.removed_by_moderation_at IS NULL
         LEFT JOIN comments c ON r.target_kind = 'COMMENT' AND c.id = r.target_id
           AND c.removed_by_moderation_at IS NULL
         LEFT JOIN profiles u ON r.target_kind = 'USER' AND u.id = r.target_id
           AND u.deletion_requested_at IS NULL
         LEFT JOIN groups g ON r.target_kind = 'GROUP' AND g.id = r.target_id AND g.name IS NOT NULL
         LEFT JOIN challenges h ON r.target_kind = 'CHALLENGE' AND h.id = r.target_id
         LEFT JOIN group_events e ON r.target_kind = 'EVENT' AND e.id = r.target_id
         WHERE r.status = 'OPEN' ORDER BY r.created_at, r.id",
    )
    .fetch_all(db)
    .await?;
    if rows.is_empty() {
        return Ok("no open reports".to_owned());
    }
    let mut out = String::new();
    for row in &rows {
        let id: Uuid = row.try_get("id")?;
        let target: Uuid = row.try_get("target_id")?;
        let field = |name: &str| row.try_get::<String, _>(name);
        writeln!(out, "report   {id}")?;
        writeln!(out, "time     {} UTC", field("reported_at")?)?;
        writeln!(out, "target   {} {target}", field("target_kind")?)?;
        writeln!(out, "reason   {}", field("reason")?)?;
        if let Some(details) = row.try_get::<Option<&str>, _>("details")? {
            writeln!(out, "details  {}", indented(details))?;
        }
        if row.try_get("available")? {
            writeln!(out, "content  {}", indented(&field("content")?))?;
        } else {
            writeln!(out, "content  no longer available")?;
        }
        if row.try_get("has_picture")? {
            writeln!(out, "picture  fitness-api reports {id} --link")?;
        }
        writeln!(out)?;
    }
    Ok(out)
}

/// Moves further lines to the right, so that text from people cannot look like another report.
fn indented(text: &str) -> String {
    text.replace('\n', "\n         ")
}

async fn picture_link(app: &App, report: Uuid) -> Result<String, Box<dyn Error>> {
    let store = app.store.as_ref().ok_or("no photo storage is configured")?;
    let key: Option<Option<String>> = sqlx::query_scalar(
        "SELECT CASE target_kind
           WHEN 'USER' THEN (SELECT avatar_object_key FROM profiles WHERE id = target_id)
           WHEN 'POST' THEN (SELECT m.object_key FROM post_media m JOIN posts p ON p.id = m.post_id
             WHERE p.id = target_id AND p.deleted_at IS NULL AND m.status = 'READY'
             ORDER BY m.position LIMIT 1) END
         FROM content_reports WHERE id = $1",
    )
    .bind(report)
    .fetch_optional(&app.db)
    .await?;
    let key = key.ok_or("there is no such report")?.ok_or("this report has no picture")?;
    Ok(store.read_url(&key, LINK_VALID))
}

async fn dismiss(db: &PgPool, report: Uuid) -> Result<String, Box<dyn Error>> {
    let mut tx = db.begin().await?;
    open_report(&mut tx, report).await?;
    sqlx::query("UPDATE content_reports SET status = 'DISMISSED', resolved_at = now() WHERE id = $1")
        .bind(report)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok("dismissed: the content stays".to_owned())
}

/// Takes the content down and closes every open report about it, as one change.
async fn remove(db: &PgPool, report: Uuid) -> Result<String, Box<dyn Error>> {
    let mut tx = db.begin().await?;
    let (kind, target) = open_report(&mut tx, report).await?;
    let found = match kind.as_str() {
        "POST" => remove_post(&mut tx, target).await?,
        "COMMENT" => remove_comment(&mut tx, target).await?,
        "GROUP" | "CHALLENGE" | "EVENT" => remove_from_group(&mut tx, &kind, target).await?,
        _ => clear_profile(&mut tx, target).await?,
    };
    if !found {
        return Err(GONE.into());
    }
    let closed = sqlx::query(
        "UPDATE content_reports SET status = 'ACTIONED', resolved_at = now()
         WHERE target_kind = $1 AND target_id = $2 AND status = 'OPEN'",
    )
    .bind(kind)
    .bind(target)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    tx.commit().await?;
    Ok(format!("removed: {closed} report(s) closed"))
}

/// Locks an open report and returns its target.
async fn open_report(db: &mut PgConnection, id: Uuid) -> Result<(String, Uuid), Box<dyn Error>> {
    let row: Option<(String, Uuid, String)> =
        sqlx::query_as("SELECT target_kind, target_id, status FROM content_reports WHERE id = $1 FOR UPDATE")
            .bind(id)
            .fetch_optional(db)
            .await?;
    match row {
        None => Err("there is no such report".into()),
        Some((kind, target, status)) if status == "OPEN" => Ok((kind, target)),
        Some(_) => Err("this report is already closed".into()),
    }
}

async fn remove_post(db: &mut PgConnection, id: Uuid) -> Result<bool, ApiError> {
    let found = sqlx::query(
        "UPDATE posts SET removed_by_moderation_at = now(), updated_at = now()
         WHERE id = $1 AND deleted_at IS NULL AND removed_by_moderation_at IS NULL",
    )
    .bind(id)
    .execute(&mut *db)
    .await?
    .rows_affected()
        > 0;
    if found {
        enqueue(db, &Job::ErasePost(id), KEEP_REMOVED).await?;
    }
    Ok(found)
}

async fn remove_comment(db: &mut PgConnection, id: Uuid) -> Result<bool, ApiError> {
    let changed = sqlx::query(
        "UPDATE comments SET removed_by_moderation_at = now()
         WHERE id = $1 AND removed_by_moderation_at IS NULL",
    )
    .bind(id)
    .execute(&mut *db)
    .await?;
    let found = changed.rows_affected() > 0;
    if found {
        // For the deletion log. The text is erased two weeks later, like a removed post.
        enqueue(db, &Job::EraseComment(id), Duration::ZERO).await?;
    }
    Ok(found)
}

/// Takes the name from a group. A challenge or event goes at once, with its numbers and answers.
async fn remove_from_group(db: &mut PgConnection, kind: &str, id: Uuid) -> Result<bool, ApiError> {
    let sql = match kind {
        "GROUP" => "UPDATE groups SET name = NULL, updated_at = now() WHERE id = $1 AND name IS NOT NULL",
        "CHALLENGE" => "DELETE FROM challenges WHERE id = $1",
        _ => "DELETE FROM group_events WHERE id = $1",
    };
    Ok(sqlx::query(sql).bind(id).execute(db).await?.rows_affected() > 0)
}

/// Takes picture, text and chosen name from a profile. The account itself stays.
async fn clear_profile(db: &mut PgConnection, id: Uuid) -> Result<bool, ApiError> {
    let old: Option<Option<String>> = sqlx::query_scalar(
        "SELECT avatar_object_key FROM profiles WHERE id = $1 AND deletion_requested_at IS NULL FOR UPDATE",
    )
    .bind(id)
    .fetch_optional(&mut *db)
    .await?;
    let Some(picture) = old else { return Ok(false) };
    sqlx::query(
        "UPDATE profiles SET display_name = username, bio = NULL, avatar_object_key = NULL,
           avatar_version = NULL, words_revision = words_revision + 1, updated_at = now() WHERE id = $1",
    )
    .bind(id)
    .execute(&mut *db)
    .await?;
    if let Some(key) = picture {
        enqueue(db, &Job::DeleteObject { key, only_if_unused: true }, Duration::ZERO).await?;
    }
    Ok(true)
}
