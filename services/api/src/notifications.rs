//! The list of notifications inside the app. A row holds only IDs, and its reason is checked each time it is read.

use axum::{
    Json, Router,
    extract::{
        Query, State,
        rejection::{JsonRejection, QueryRejection},
    },
    http::StatusCode,
    routing::{get, put},
};
use fitness_contracts::{GroupRef, NotificationsSeenRequest, Page, SocialNotification, UnreadCount};
use serde::{Deserialize, de::value::StrDeserializer};
use sqlx::{AssertSqlSafe, PgConnection, Row, postgres::PgRow};
use uuid::Uuid;

use crate::{
    App,
    error::ApiError,
    posts::{CURSOR_MICROS, PageQuery, Window},
    shared::{CARD, Cursor, Member, card},
};

pub use fitness_contracts::NotificationKind as Kind;

const MOST_COUNTED: i64 = 99;

pub fn routes() -> Router<App> {
    Router::new()
        .route("/notifications", get(list))
        .route("/notifications/unread", get(unread))
        .route("/notifications/seen", put(seen))
}

fn kind_text(kind: Kind) -> &'static str {
    match kind {
        Kind::FriendRequest => "FRIEND_REQUEST",
        Kind::FriendAccepted => "FRIEND_ACCEPTED",
        Kind::PostComment => "POST_COMMENT",
        Kind::PostReaction => "POST_REACTION",
        Kind::GroupInvite => "GROUP_INVITE",
        Kind::GroupJoined => "GROUP_JOINED",
        Kind::GroupOwner => "GROUP_OWNER",
        Kind::GroupPost => "GROUP_POST",
        Kind::ChallengeNew => "CHALLENGE_NEW",
        Kind::EventNew => "EVENT_NEW",
        Kind::EventChanged => "EVENT_CHANGED",
        Kind::EventCancelled => "EVENT_CANCELLED",
    }
}

/// Call it inside the transaction of the change. The same thing again moves its row to the top.
pub async fn notify(
    db: &mut PgConnection,
    kind: Kind,
    actor: Uuid,
    target: Uuid,
    recipients: &[Uuid],
) -> Result<(), ApiError> {
    if recipients.is_empty() {
        return Ok(());
    }
    // In the order of the people, so that two changes at once never wait for each other.
    sqlx::query(
        "INSERT INTO notifications (recipient_id, actor_id, kind, target_id)
         SELECT DISTINCT r, $1, $2, $3 FROM unnest($4::uuid[]) r WHERE r <> $1 AND NOT is_blocked(r, $1)
         ORDER BY r
         ON CONFLICT (recipient_id, kind, actor_id, target_id) DO UPDATE SET created_at = now()",
    )
    .bind(actor)
    .bind(kind_text(kind))
    .bind(target)
    .bind(recipients)
    .execute(db)
    .await?;
    Ok(())
}

async fn list(
    State(app): State<App>,
    Member(viewer): Member,
    query: Result<Query<PageQuery>, QueryRejection>,
) -> Result<Json<Page<SocialNotification>>, ApiError> {
    let window = Window::new(query)?;
    let sql = format!(
        "SELECT n.id, n.kind, n.target_id, {CARD}, g.id AS group_id, g.name AS group_name,
           COALESCE(c.title, e.title) AS title, n.created_at > me.notifications_seen_at AS is_new,
           (extract(epoch FROM n.created_at) * 1000000)::bigint AS micros
         FROM notifications n
         JOIN profiles me ON me.id = n.recipient_id
         JOIN profiles u ON u.id = n.actor_id
         LEFT JOIN challenges c ON n.kind = 'CHALLENGE_NEW' AND c.id = n.target_id
         LEFT JOIN group_events e ON n.kind IN ('EVENT_NEW', 'EVENT_CHANGED') AND e.id = n.target_id
         LEFT JOIN groups g ON g.id = COALESCE(c.group_id, e.group_id,
           CASE WHEN n.kind LIKE 'GROUP_%' OR n.kind = 'EVENT_CANCELLED' THEN n.target_id END)
         WHERE n.recipient_id = $1
           AND (n.created_at, n.id) < (
             COALESCE(timestamptz 'epoch' + $2::bigint * interval '1 microsecond', 'infinity'),
             COALESCE($3::uuid, 'ffffffff-ffff-ffff-ffff-ffffffffffff'))
           AND can_view_notification(n)
         ORDER BY n.created_at DESC, n.id DESC LIMIT $4"
    );
    let rows = sqlx::query(AssertSqlSafe(sql))
        .bind(viewer)
        .bind(window.micros)
        .bind(window.id)
        .bind(window.limit + 1)
        .fetch_all(&app.db)
        .await?;
    let mut found = rows.iter().map(from_row).collect::<Result<Vec<_>, _>>()?;
    let next_cursor = window.cut(&mut found, |(item, micros)| Cursor { micros: *micros, id: item.id });
    Ok(Json(Page { items: found.into_iter().map(|(item, _)| item).collect(), next_cursor }))
}

fn from_row(row: &PgRow) -> Result<(SocialNotification, i64), sqlx::Error> {
    let kind = Kind::deserialize(StrDeserializer::<serde::de::value::Error>::new(row.try_get("kind")?))
        .map_err(|error| sqlx::Error::Decode(error.into()))?;
    let group: Option<Uuid> = row.try_get("group_id")?;
    let name = row.try_get("group_name")?;
    let micros: i64 = row.try_get("micros")?;
    let item = SocialNotification {
        id: row.try_get("id")?,
        kind,
        actor: card(row)?,
        target_id: row.try_get("target_id")?,
        group: group.map(|id| GroupRef { id, name }),
        title: row.try_get("title")?,
        created_at_ms: micros / 1000,
        is_new: row.try_get("is_new")?,
    };
    Ok((item, micros))
}

async fn unread(State(app): State<App>, Member(viewer): Member) -> Result<Json<UnreadCount>, ApiError> {
    let count = sqlx::query_scalar(
        "SELECT count(*) FROM (
           SELECT 1 FROM notifications n JOIN profiles me ON me.id = n.recipient_id
           WHERE n.recipient_id = $1 AND n.created_at > me.notifications_seen_at AND can_view_notification(n)
           LIMIT $2) counted",
    )
    .bind(viewer)
    .bind(MOST_COUNTED)
    .fetch_one(&app.db)
    .await?;
    Ok(Json(UnreadCount { count }))
}

/// Moves the mark forward only, and never past now. The phone knows whole milliseconds, so the rest of that
/// millisecond counts as seen.
async fn seen(
    State(app): State<App>,
    Member(viewer): Member,
    body: Result<Json<NotificationsSeenRequest>, JsonRejection>,
) -> Result<StatusCode, ApiError> {
    let Json(body) = body?;
    let until = body.until_ms.clamp(0, CURSOR_MICROS.end() / 1000);
    sqlx::query(
        "UPDATE profiles SET notifications_seen_at = GREATEST(notifications_seen_at,
           LEAST(timestamptz 'epoch' + ($2::bigint + 1) * interval '1 millisecond', now())) WHERE id = $1",
    )
    .bind(viewer)
    .bind(until)
    .execute(&app.db)
    .await?;
    Ok(StatusCode::NO_CONTENT)
}
