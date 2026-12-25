//! What the server keeps about a person besides profile, people, posts and pictures. Only for themselves.

use axum::{
    Json, Router,
    extract::{Query, State, rejection::QueryRejection},
    routing::get,
};
use fitness_contracts::{
    Page,
    rest::{ExportEntry, ExportPart},
};
use serde::Deserialize;
use sqlx::Row;
use uuid::Uuid;

use crate::{
    App,
    error::ApiError,
    shared::{Cursor, Member},
};

const PAGE: usize = 50;

pub fn routes() -> Router<App> {
    Router::new().route("/me/export", get(export))
}

#[derive(Deserialize)]
struct ExportQuery {
    part: ExportPart,
    cursor: Option<String>,
}

/// Rows of the person in `$1`: ID, time, the post if there is one, value and text.
const fn rows(part: ExportPart) -> &'static str {
    macro_rules! page {
        ($rows:literal) => {
            concat!(
                "SELECT id, value, text, (extract(epoch FROM at) * 1000000)::bigint AS micros,
                   CASE WHEN can_view_post($1, post) THEN post END AS post FROM (",
                $rows,
                ") r WHERE $2::bigint IS NULL
                   OR ((extract(epoch FROM at) * 1000000)::bigint, id) > ($2, $3)
                 ORDER BY micros, id LIMIT $4"
            )
        };
    }
    match part {
        ExportPart::Comments => page!(
            "SELECT id, created_at AS at, post_id AS post, NULL AS value, body AS text
             FROM comments WHERE author_id = $1"
        ),
        ExportPart::Reactions => page!(
            "SELECT post_id AS id, created_at AS at, post_id AS post, kind AS value, NULL AS text
             FROM reactions WHERE user_id = $1"
        ),
        ExportPart::HiddenPosts => page!(
            "SELECT post_id AS id, created_at AS at, post_id AS post, NULL AS value, NULL AS text
             FROM hidden_posts WHERE user_id = $1"
        ),
        ExportPart::Reports => page!(
            "SELECT id, created_at AS at, NULL::uuid AS post, reason AS value, details AS text
             FROM content_reports WHERE reporter_id = $1"
        ),
        ExportPart::Account => page!(
            "SELECT md5(e.value)::uuid AS id, e.at, NULL::uuid AS post, e.value, NULL AS text
             FROM profiles p, LATERAL (VALUES (p.created_at, 'CREATED'),
               (p.adult_confirmed_at, 'ADULT_CONFIRMED'),
               (p.terms_accepted_at, 'TERMS_ACCEPTED ' || p.terms_version)) e (at, value)
             WHERE p.id = $1"
        ),
        // Two rows can be about the same group, challenge or event, so the ID is made from the value too.
        ExportPart::Groups => page!(
            "SELECT md5(e.id::text || e.value)::uuid AS id, e.at, NULL::uuid AS post, e.value, e.text FROM (
               SELECT g.id, m.joined_at AS at, CASE WHEN g.owner_id = $1 THEN 'OWNER' ELSE 'MEMBER' END AS value,
                 CASE WHEN g.owner_id = $1 THEN g.name END AS text
               FROM group_members m JOIN groups g ON g.id = m.group_id
               WHERE m.user_id = $1 AND m.status = 'JOINED'
               UNION ALL SELECT id, created_at, 'CHALLENGE', title FROM challenges WHERE creator_id = $1
               UNION ALL SELECT c.id, n.shared_at, 'NUMBER ' || c.kind || ' ' || n.value, NULL
               FROM challenge_numbers n JOIN challenges c ON c.id = n.challenge_id WHERE n.user_id = $1
               UNION ALL SELECT id, created_at, 'EVENT', concat_ws(E'\\n', title, place, note)
               FROM group_events WHERE creator_id = $1
               UNION ALL SELECT event_id, answered_at, 'ANSWER ' || answer, NULL
               FROM event_answers WHERE user_id = $1) e"
        ),
    }
}

/// Oldest first. A row about a post that the person cannot see any more stays, without the post.
async fn export(
    State(app): State<App>,
    Member(viewer): Member,
    query: Result<Query<ExportQuery>, QueryRejection>,
) -> Result<Json<Page<ExportEntry>>, ApiError> {
    let Query(query) = query.map_err(|_| ApiError::Malformed)?;
    let after = Cursor::decode(query.cursor.as_deref())?;
    let mut found = sqlx::query(rows(query.part))
        .bind(viewer)
        .bind(after.map(|c| c.micros))
        .bind(after.map_or(Uuid::nil(), |c| c.id))
        .bind(PAGE as i64 + 1)
        .fetch_all(&app.db)
        .await?;
    let has_more = found.len() > PAGE;
    found.truncate(PAGE);
    let next_cursor = match found.last().filter(|_| has_more) {
        Some(row) => Some(Cursor { micros: row.try_get("micros")?, id: row.try_get("id")? }.encode()),
        None => None,
    };
    let items = found
        .iter()
        .map(|row| {
            Ok(ExportEntry {
                created_at_ms: row.try_get::<i64, _>("micros")? / 1000,
                post_id: row.try_get("post")?,
                value: row.try_get("value")?,
                text: row.try_get("text")?,
            })
        })
        .collect::<Result<_, sqlx::Error>>()?;
    Ok(Json(Page { items, next_cursor }))
}
