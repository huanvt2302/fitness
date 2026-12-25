//! Events of a group (F20). Answers are optional.

use axum::{
    Json, Router,
    extract::{State, rejection::JsonRejection},
    http::StatusCode,
    routing::{post, put},
};
use fitness_contracts::{
    EventAnswer, EventPerson, GroupDetail, GroupEvent,
    rest::{EventAnswerBody, EventBody},
};
use fitness_domain::social::{event_note, event_place, event_start, item_title};
use jiff::Timestamp;
use sqlx::{AssertSqlSafe, PgConnection, Row};
use uuid::Uuid;

use crate::{
    App,
    error::ApiError,
    groups::{detail, enter, others},
    limits::Limit,
    notifications::{Kind, notify},
    shared::{CARD, Member, Path, card},
};

const MAX_COMING: i64 = 20;
const PAST: ApiError = ApiError::ConflictIn("event", "past");

pub fn routes() -> Router<App> {
    Router::new()
        .route("/groups/{id}/events", post(create))
        .route("/events/{id}", put(change).delete(remove))
        .route("/events/{id}/answer", put(answer).delete(take_back))
}

fn answer_text(answer: EventAnswer) -> &'static str {
    match answer {
        EventAnswer::Going => "GOING",
        EventAnswer::Maybe => "MAYBE",
        EventAnswer::NotGoing => "NOT_GOING",
    }
}

fn answer_from(text: &str) -> Result<EventAnswer, sqlx::Error> {
    match text {
        "GOING" => Ok(EventAnswer::Going),
        "MAYBE" => Ok(EventAnswer::Maybe),
        "NOT_GOING" => Ok(EventAnswer::NotGoing),
        _ => Err(sqlx::Error::Decode("an unknown answer".into())),
    }
}

/// The events that `viewer` may see, up to 30 days after they began, with the answers by name.
pub(crate) async fn of_group(
    db: &mut PgConnection,
    viewer: Uuid,
    group: Uuid,
    is_owner: bool,
) -> Result<Vec<GroupEvent>, ApiError> {
    let sql = format!(
        "SELECT e.id, {CARD}, e.title, e.place, e.note, e.starts_at > now() AS is_coming,
           (extract(epoch FROM e.starts_at) * 1000)::bigint AS starts_at
         FROM group_events e JOIN profiles u ON u.id = e.creator_id
         WHERE e.group_id = $2 AND e.starts_at >= now() - interval '30 days'
           AND can_view_in_group($1, e.group_id, e.creator_id)
         ORDER BY e.starts_at, e.id"
    );
    let rows = sqlx::query(AssertSqlSafe(sql)).bind(viewer).bind(group).fetch_all(&mut *db).await?;
    let mut events = Vec::with_capacity(rows.len());
    for row in &rows {
        let creator = card(row)?;
        events.push(GroupEvent {
            id: row.try_get("id")?,
            can_change: creator.id == viewer && row.try_get("is_coming")?,
            can_delete: is_owner || creator.id == viewer,
            creator,
            title: row.try_get("title")?,
            place: row.try_get("place")?,
            note: row.try_get("note")?,
            starts_at_ms: row.try_get("starts_at")?,
            answers: Vec::new(),
        });
    }
    let sql = format!(
        "SELECT a.event_id, {CARD}, a.answer FROM event_answers a JOIN profiles u ON u.id = a.user_id
         WHERE a.event_id = ANY($3) AND can_view_in_group($1, $2, a.user_id)
         ORDER BY lower(u.display_name), u.id"
    );
    let ids: Vec<Uuid> = events.iter().map(|event| event.id).collect();
    let rows = sqlx::query(AssertSqlSafe(sql)).bind(viewer).bind(group).bind(ids).fetch_all(db).await?;
    for row in &rows {
        let id: Uuid = row.try_get("event_id")?;
        if let Some(event) = events.iter_mut().find(|event| event.id == id) {
            event
                .answers
                .push(EventPerson { user: card(row)?, answer: answer_from(row.try_get("answer")?)? });
        }
    }
    Ok(events)
}

struct Texts {
    title: String,
    place: Option<String>,
    note: Option<String>,
}

fn check(body: &EventBody) -> Result<Texts, ApiError> {
    let texts = Texts {
        title: item_title(&body.title)?,
        place: body.place.as_deref().map(event_place).transpose()?.flatten(),
        note: body.note.as_deref().map(event_note).transpose()?.flatten(),
    };
    event_start(body.starts_at_ms, Timestamp::now().as_millisecond())?;
    Ok(texts)
}

async fn create(
    State(app): State<App>,
    Member(viewer): Member,
    Path(group): Path<Uuid>,
    body: Result<Json<EventBody>, JsonRejection>,
) -> Result<(StatusCode, Json<GroupDetail>), ApiError> {
    app.limits.check(viewer, Limit::GroupItem)?;
    let Json(body) = body?;
    let id = body.id.ok_or(ApiError::Malformed)?;
    let mut tx = app.db.begin().await?;
    enter(&mut tx, viewer, group).await?;
    let texts = check(&body)?;
    let is_repeat: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM group_events WHERE id = $1 AND group_id = $2 AND creator_id = $3)",
    )
    .bind(id)
    .bind(group)
    .bind(viewer)
    .fetch_one(&mut *tx)
    .await?;
    if !is_repeat {
        let coming: i64 =
            sqlx::query_scalar("SELECT count(*) FROM group_events WHERE group_id = $1 AND starts_at > now()")
                .bind(group)
                .fetch_one(&mut *tx)
                .await?;
        if coming >= MAX_COMING {
            return Err(ApiError::ConflictIn("event", "limit"));
        }
        let created = sqlx::query(
            "INSERT INTO group_events (id, group_id, creator_id, title, place, note, starts_at)
             VALUES ($1, $2, $3, $4, $5, $6, timestamptz 'epoch' + $7 * interval '1 millisecond')
             ON CONFLICT (id) DO NOTHING",
        )
        .bind(id)
        .bind(group)
        .bind(viewer)
        .bind(texts.title)
        .bind(texts.place)
        .bind(texts.note)
        .bind(body.starts_at_ms)
        .execute(&mut *tx)
        .await?
        .rows_affected();
        if created == 0 {
            return Err(ApiError::Conflict);
        }
        let recipients = others(&mut tx, group, viewer).await?;
        notify(&mut tx, Kind::EventNew, viewer, id, &recipients).await?;
    }
    let group = detail(&mut tx, viewer, group).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(group)))
}

struct Found {
    group: Uuid,
    group_owner: Uuid,
    creator: Uuid,
    has_begun: bool,
}

/// Locks the group of an event that `viewer` can see. Otherwise 404.
async fn find(db: &mut PgConnection, viewer: Uuid, id: Uuid) -> Result<Found, ApiError> {
    let group: Uuid = sqlx::query_scalar("SELECT group_id FROM group_events WHERE id = $1")
        .bind(id)
        .fetch_optional(&mut *db)
        .await?
        .ok_or(ApiError::NotFound)?;
    let group_owner = enter(db, viewer, group).await?;
    let (creator, has_begun) = sqlx::query_as(
        "SELECT creator_id, starts_at <= now() FROM group_events
         WHERE id = $2 AND can_view_in_group($1, group_id, creator_id)",
    )
    .bind(viewer)
    .bind(id)
    .fetch_optional(db)
    .await?
    .ok_or(ApiError::NotFound)?;
    Ok(Found { group, group_owner, creator, has_begun })
}

/// Keeps all answers. Only a new time or place is worth a notification (E2).
async fn change(
    State(app): State<App>,
    Member(viewer): Member,
    Path(id): Path<Uuid>,
    body: Result<Json<EventBody>, JsonRejection>,
) -> Result<Json<GroupDetail>, ApiError> {
    let Json(body) = body?;
    if body.id.is_some() {
        return Err(ApiError::Malformed);
    }
    let mut tx = app.db.begin().await?;
    let found = find(&mut tx, viewer, id).await?;
    if found.creator != viewer {
        return Err(ApiError::Forbidden);
    }
    let texts = check(&body)?;
    if found.has_begun {
        return Err(PAST);
    }
    let is_moved: bool = sqlx::query_scalar(
        "UPDATE group_events e SET title = $2, place = $3, note = $4,
           starts_at = timestamptz 'epoch' + $5 * interval '1 millisecond', updated_at = now()
         FROM group_events old WHERE e.id = $1 AND old.id = e.id
         RETURNING (old.starts_at, old.place) IS DISTINCT FROM (e.starts_at, e.place)",
    )
    .bind(id)
    .bind(texts.title)
    .bind(texts.place)
    .bind(texts.note)
    .bind(body.starts_at_ms)
    .fetch_one(&mut *tx)
    .await?;
    if is_moved {
        let people = expected(&mut tx, id).await?;
        notify(&mut tx, Kind::EventChanged, viewer, id, &people).await?;
    }
    let group = detail(&mut tx, viewer, found.group).await?;
    tx.commit().await?;
    Ok(Json(group))
}

/// Who answered that they come, or may come, to an event that has not begun.
async fn expected(db: &mut PgConnection, event: Uuid) -> Result<Vec<Uuid>, ApiError> {
    Ok(sqlx::query_scalar(
        "SELECT a.user_id FROM event_answers a JOIN group_events e ON e.id = a.event_id
         WHERE e.id = $1 AND e.starts_at > now() AND a.answer IN ('GOING', 'MAYBE')",
    )
    .bind(event)
    .fetch_all(db)
    .await?)
}

async fn cancel(db: &mut PgConnection, event: Uuid, group: Uuid, actor: Uuid) -> Result<(), ApiError> {
    let people = expected(db, event).await?;
    sqlx::query("DELETE FROM group_events WHERE id = $1").bind(event).execute(&mut *db).await?;
    notify(db, Kind::EventCancelled, actor, group, &people).await
}

/// Deletes the events that a person made, in one group or everywhere. With `until`, a time in microseconds, newer
/// ones stay.
pub(crate) async fn delete_of(
    db: &mut PgConnection,
    creator: Uuid,
    group: Option<Uuid>,
    until: Option<i64>,
) -> Result<(), ApiError> {
    let events: Vec<(Uuid, Uuid)> = sqlx::query_as(
        "SELECT id, group_id FROM group_events WHERE creator_id = $1 AND ($2::uuid IS NULL OR group_id = $2)
           AND ($3::bigint IS NULL OR extract(epoch FROM created_at) * 1000000 <= $3) ORDER BY id",
    )
    .bind(creator)
    .bind(group)
    .bind(until)
    .fetch_all(&mut *db)
    .await?;
    for (event, group) in events {
        cancel(db, event, group, creator).await?;
    }
    Ok(())
}

async fn remove(
    State(app): State<App>,
    Member(viewer): Member,
    Path(id): Path<Uuid>,
) -> Result<Json<GroupDetail>, ApiError> {
    let mut tx = app.db.begin().await?;
    let found = find(&mut tx, viewer, id).await?;
    if ![found.creator, found.group_owner].contains(&viewer) {
        return Err(ApiError::Forbidden);
    }
    cancel(&mut tx, id, found.group, viewer).await?;
    let group = detail(&mut tx, viewer, found.group).await?;
    tx.commit().await?;
    Ok(Json(group))
}

async fn answer(
    State(app): State<App>,
    Member(viewer): Member,
    Path(id): Path<Uuid>,
    body: Result<Json<EventAnswerBody>, JsonRejection>,
) -> Result<Json<GroupDetail>, ApiError> {
    let Json(body) = body?;
    let mut tx = app.db.begin().await?;
    let found = find(&mut tx, viewer, id).await?;
    if found.has_begun {
        return Err(PAST);
    }
    sqlx::query(
        "INSERT INTO event_answers (event_id, user_id, answer) VALUES ($1, $2, $3)
         ON CONFLICT (event_id, user_id) DO UPDATE SET answer = excluded.answer, answered_at = now()",
    )
    .bind(id)
    .bind(viewer)
    .bind(answer_text(body.answer))
    .execute(&mut *tx)
    .await?;
    let group = detail(&mut tx, viewer, found.group).await?;
    tx.commit().await?;
    Ok(Json(group))
}

async fn take_back(
    State(app): State<App>,
    Member(viewer): Member,
    Path(id): Path<Uuid>,
) -> Result<Json<GroupDetail>, ApiError> {
    let mut tx = app.db.begin().await?;
    let found = find(&mut tx, viewer, id).await?;
    sqlx::query("DELETE FROM event_answers WHERE event_id = $1 AND user_id = $2")
        .bind(id)
        .bind(viewer)
        .execute(&mut *tx)
        .await?;
    let group = detail(&mut tx, viewer, found.group).await?;
    tx.commit().await?;
    Ok(Json(group))
}
