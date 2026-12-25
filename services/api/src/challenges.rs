//! Challenges of a group (F19). The server holds one number for each person who chose to share it.

use axum::{
    Json, Router,
    extract::{State, rejection::JsonRejection},
    http::StatusCode,
    routing::{delete, post, put},
};
use fitness_contracts::{
    Challenge, ChallengeKind, ChallengeNumber, GroupDetail,
    rest::{ChallengeNumberBody, CreateChallengeBody},
};
use fitness_domain::{
    challenge::{self, check_dates, may_be_open_at},
    social::item_title,
};
use jiff::{Timestamp, civil::Date, tz::TimeZone};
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

const MAX_OPEN: i64 = 5;

pub fn routes() -> Router<App> {
    Router::new()
        .route("/groups/{id}/challenges", post(create))
        .route("/challenges/{id}", delete(remove))
        .route("/challenges/{id}/number", put(share).delete(take_back))
}

fn kind_text(kind: ChallengeKind) -> &'static str {
    match kind {
        ChallengeKind::Workouts => "WORKOUTS",
        ChallengeKind::ActiveMinutes => "ACTIVE_MINUTES",
        ChallengeKind::RunDistance => "RUN_DISTANCE",
    }
}

fn kind(text: &str) -> Result<ChallengeKind, sqlx::Error> {
    match text {
        "WORKOUTS" => Ok(ChallengeKind::Workouts),
        "ACTIVE_MINUTES" => Ok(ChallengeKind::ActiveMinutes),
        "RUN_DISTANCE" => Ok(ChallengeKind::RunDistance),
        _ => Err(sqlx::Error::Decode("an unknown kind of challenge".into())),
    }
}

/// The challenges that `viewer` may see, up to 30 days after their end, with the numbers by name.
pub(crate) async fn of_group(
    db: &mut PgConnection,
    viewer: Uuid,
    group: Uuid,
    is_owner: bool,
) -> Result<Vec<Challenge>, ApiError> {
    let sql = format!(
        "SELECT c.id, {CARD}, c.title, c.kind, c.target, c.start_date::text, c.end_date::text
         FROM challenges c JOIN profiles u ON u.id = c.creator_id
         WHERE c.group_id = $2 AND c.end_date >= (now() AT TIME ZONE 'UTC')::date - 30
           AND can_view_in_group($1, c.group_id, c.creator_id)
         ORDER BY c.start_date DESC, c.created_at DESC, c.id"
    );
    let rows = sqlx::query(AssertSqlSafe(sql)).bind(viewer).bind(group).fetch_all(&mut *db).await?;
    let mut challenges = Vec::with_capacity(rows.len());
    for row in &rows {
        let creator = card(row)?;
        challenges.push(Challenge {
            id: row.try_get("id")?,
            can_delete: is_owner || creator.id == viewer,
            creator,
            title: row.try_get("title")?,
            kind: kind(row.try_get("kind")?)?,
            target: row.try_get::<i32, _>("target")?.unsigned_abs(),
            start_date: row.try_get("start_date")?,
            end_date: row.try_get("end_date")?,
            numbers: Vec::new(),
        });
    }
    let sql = format!(
        "SELECT n.challenge_id, {CARD}, n.value, (extract(epoch FROM n.shared_at) * 1000)::bigint AS shared_at
         FROM challenge_numbers n JOIN profiles u ON u.id = n.user_id
         WHERE n.challenge_id = ANY($3) AND can_view_in_group($1, $2, n.user_id)
         ORDER BY lower(u.display_name), u.id"
    );
    let ids: Vec<Uuid> = challenges.iter().map(|challenge| challenge.id).collect();
    let rows = sqlx::query(AssertSqlSafe(sql)).bind(viewer).bind(group).bind(ids).fetch_all(db).await?;
    for row in &rows {
        let id: Uuid = row.try_get("challenge_id")?;
        if let Some(challenge) = challenges.iter_mut().find(|challenge| challenge.id == id) {
            challenge.numbers.push(ChallengeNumber {
                user: card(row)?,
                value: row.try_get::<i32, _>("value")?.unsigned_abs(),
                shared_at_ms: row.try_get("shared_at")?,
            });
        }
    }
    Ok(challenges)
}

async fn create(
    State(app): State<App>,
    Member(viewer): Member,
    Path(group): Path<Uuid>,
    body: Result<Json<CreateChallengeBody>, JsonRejection>,
) -> Result<(StatusCode, Json<GroupDetail>), ApiError> {
    app.limits.check(viewer, Limit::GroupItem)?;
    let Json(body) = body?;
    let mut tx = app.db.begin().await?;
    enter(&mut tx, viewer, group).await?;
    let title = item_title(&body.title)?;
    challenge::ChallengeKind::from(body.kind).check_target(body.target)?;
    let date = |text: &str, field| text.parse::<Date>().map_err(|_| ApiError::Invalid(field, "invalid"));
    let (start, end) = (date(&body.start_date, "startDate")?, date(&body.end_date, "endDate")?);
    check_dates(start, end, TimeZone::UTC.to_datetime(Timestamp::now()).date(), 1)?;
    let is_repeat: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM challenges WHERE id = $1 AND group_id = $2 AND creator_id = $3)",
    )
    .bind(body.id)
    .bind(group)
    .bind(viewer)
    .fetch_one(&mut *tx)
    .await?;
    if !is_repeat {
        let open: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM challenges
             WHERE group_id = $1 AND end_date >= (now() AT TIME ZONE 'UTC')::date",
        )
        .bind(group)
        .fetch_one(&mut *tx)
        .await?;
        if open >= MAX_OPEN {
            return Err(ApiError::ConflictIn("challenge", "limit"));
        }
        let created = sqlx::query(
            "INSERT INTO challenges (id, group_id, creator_id, title, kind, target, start_date, end_date)
             VALUES ($1, $2, $3, $4, $5, $6, $7::date, $8::date) ON CONFLICT (id) DO NOTHING",
        )
        .bind(body.id)
        .bind(group)
        .bind(viewer)
        .bind(title)
        .bind(kind_text(body.kind))
        .bind(i64::from(body.target))
        .bind(start.to_string())
        .bind(end.to_string())
        .execute(&mut *tx)
        .await?
        .rows_affected();
        if created == 0 {
            return Err(ApiError::Conflict);
        }
        let recipients = others(&mut tx, group, viewer).await?;
        notify(&mut tx, Kind::ChallengeNew, viewer, body.id, &recipients).await?;
    }
    let group = detail(&mut tx, viewer, group).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(group)))
}

struct Found {
    group: Uuid,
    group_owner: Uuid,
    creator: Uuid,
    kind: ChallengeKind,
    start: Date,
    end: Date,
}

/// Locks the group of a challenge that `viewer` can see. Otherwise 404.
async fn find(db: &mut PgConnection, viewer: Uuid, id: Uuid) -> Result<Found, ApiError> {
    let group: Uuid = sqlx::query_scalar("SELECT group_id FROM challenges WHERE id = $1")
        .bind(id)
        .fetch_optional(&mut *db)
        .await?
        .ok_or(ApiError::NotFound)?;
    let group_owner = enter(db, viewer, group).await?;
    let row: (Uuid, String, String, String) = sqlx::query_as(
        "SELECT creator_id, kind, start_date::text, end_date::text FROM challenges
         WHERE id = $2 AND can_view_in_group($1, group_id, creator_id)",
    )
    .bind(viewer)
    .bind(id)
    .fetch_optional(db)
    .await?
    .ok_or(ApiError::NotFound)?;
    let date = |text: &str| text.parse().map_err(|_| sqlx::Error::Decode("not a date".into()));
    Ok(Found {
        group,
        group_owner,
        creator: row.0,
        kind: kind(&row.1)?,
        start: date(&row.2)?,
        end: date(&row.3)?,
    })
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
    sqlx::query("DELETE FROM challenges WHERE id = $1").bind(id).execute(&mut *tx).await?;
    let group = detail(&mut tx, viewer, found.group).await?;
    tx.commit().await?;
    Ok(Json(group))
}

/// Replaces an earlier number. It never changes by itself.
async fn share(
    State(app): State<App>,
    Member(viewer): Member,
    Path(id): Path<Uuid>,
    body: Result<Json<ChallengeNumberBody>, JsonRejection>,
) -> Result<Json<GroupDetail>, ApiError> {
    let Json(body) = body?;
    let mut tx = app.db.begin().await?;
    let found = find(&mut tx, viewer, id).await?;
    challenge::ChallengeKind::from(found.kind).check_value(body.value)?;
    if !may_be_open_at(found.start, found.end, Timestamp::now()) {
        return Err(ApiError::ConflictIn("challenge", "closed"));
    }
    sqlx::query(
        "INSERT INTO challenge_numbers (challenge_id, user_id, value) VALUES ($1, $2, $3)
         ON CONFLICT (challenge_id, user_id) DO UPDATE SET value = excluded.value, shared_at = now()",
    )
    .bind(id)
    .bind(viewer)
    .bind(i64::from(body.value))
    .execute(&mut *tx)
    .await?;
    let group = detail(&mut tx, viewer, found.group).await?;
    tx.commit().await?;
    Ok(Json(group))
}

/// Always possible, also long after the end.
async fn take_back(
    State(app): State<App>,
    Member(viewer): Member,
    Path(id): Path<Uuid>,
) -> Result<Json<GroupDetail>, ApiError> {
    let mut tx = app.db.begin().await?;
    let found = find(&mut tx, viewer, id).await?;
    sqlx::query("DELETE FROM challenge_numbers WHERE challenge_id = $1 AND user_id = $2")
        .bind(id)
        .bind(viewer)
        .execute(&mut *tx)
        .await?;
    let group = detail(&mut tx, viewer, found.group).await?;
    tx.commit().await?;
    Ok(Json(group))
}
