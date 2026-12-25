//! Private groups (F18): members, invitations, and the posts of a group. Rules G1 to G11 are in
//! `specs/phase-6-design.md`.

use std::time::Duration;

use axum::{
    Json, Router,
    extract::{
        Query, State,
        rejection::{JsonRejection, QueryRejection},
    },
    http::StatusCode,
    routing::{delete, get, post, put},
};
use fitness_contracts::{
    GroupCard, GroupDetail, GroupInvite, Groups, Page, Person, Post,
    rest::{CreateGroupBody, GroupNameBody},
};
use fitness_domain::social::group_name;
use sqlx::{AssertSqlSafe, PgConnection, Row};
use uuid::Uuid;

use crate::{
    App, challenges,
    error::ApiError,
    events,
    jobs::{Job, enqueue},
    limits::Limit,
    notifications::{Kind, notify},
    people::{RELATION, WITH_FRIENDSHIP, person},
    posts::{PageQuery, Window, assemble},
    shared::{CARD, Cursor, Member, Path, card},
};

const MAX_OWNED: i64 = 5;
const MAX_JOINED: i64 = 20;
/// Declined invitations count too, because the owner sees them as open.
const MAX_PEOPLE: i64 = 30;
const MAX_INVITES_SHOWN: usize = 50;
const OWNER: ApiError = ApiError::ConflictIn("group", "owner");

pub fn routes() -> Router<App> {
    Router::new()
        .route("/groups", get(list).post(create))
        .route("/groups/{id}", get(read).patch(rename).delete(remove_group))
        .route("/groups/{id}/accept", post(accept))
        .route("/groups/{id}/decline", post(decline))
        .route("/groups/{id}/membership", delete(leave))
        .route("/groups/{id}/members/{userId}", put(invite).delete(remove))
        .route("/groups/{id}/owner/{userId}", post(hand_over))
        .route("/groups/{id}/posts", get(posts))
}

// Reading

async fn list(State(app): State<App>, Member(viewer): Member) -> Result<Json<Groups>, ApiError> {
    let sql = format!(
        "SELECT g.id, g.name, m.status, {CARD}, g.owner_id = $1 AS is_owner,
           (extract(epoch FROM m.created_at) * 1000)::bigint AS invited_at,
           (SELECT count(*) FROM group_members o JOIN profiles p ON p.id = o.user_id
            WHERE o.group_id = g.id AND o.status = 'JOINED' AND p.deletion_requested_at IS NULL
              AND NOT is_blocked($1, p.id)) AS member_count
         FROM group_members m JOIN groups g ON g.id = m.group_id JOIN profiles u ON u.id = g.owner_id
         WHERE m.user_id = $1 AND m.withdrawn_at IS NULL AND NOT is_blocked($1, g.owner_id)
           AND u.deletion_requested_at IS NULL
         ORDER BY (m.status <> 'JOINED'), CASE WHEN m.status = 'JOINED' THEN lower(g.name) END,
           m.created_at DESC, g.id"
    );
    let rows = sqlx::query(AssertSqlSafe(sql)).bind(viewer).fetch_all(&app.db).await?;
    let mut groups = Groups { groups: Vec::new(), invites: Vec::new(), declined: Vec::new() };
    for row in &rows {
        let (id, name, member_count) =
            (row.try_get("id")?, row.try_get("name")?, row.try_get("member_count")?);
        let status: &str = row.try_get("status")?;
        if status == "JOINED" {
            groups.groups.push(GroupCard { id, name, is_owner: row.try_get("is_owner")?, member_count });
            continue;
        }
        let invites = if status == "INVITED" { &mut groups.invites } else { &mut groups.declined };
        if invites.len() < MAX_INVITES_SHOWN {
            let invited_at_ms = row.try_get("invited_at")?;
            invites.push(GroupInvite { id, name, owner: card(row)?, member_count, invited_at_ms });
        }
    }
    Ok(Json(groups))
}

async fn read(
    State(app): State<App>,
    Member(viewer): Member,
    Path(group): Path<Uuid>,
) -> Result<Json<GroupDetail>, ApiError> {
    let mut db = app.db.acquire().await?;
    detail(&mut db, viewer, group).await.map(Json)
}

/// The whole group as `viewer` may see it, or 404 for someone who is not in it.
pub async fn detail(db: &mut PgConnection, viewer: Uuid, group: Uuid) -> Result<GroupDetail, ApiError> {
    let (name, owner_id): (Option<String>, Uuid) =
        sqlx::query_as("SELECT name, owner_id FROM groups WHERE id = $2 AND is_group_member(id, $1)")
            .bind(viewer)
            .bind(group)
            .fetch_optional(&mut *db)
            .await?
            .ok_or(ApiError::NotFound)?;
    let is_owner = owner_id == viewer;
    let sql = format!(
        "SELECT {CARD}, {RELATION}, m.status = 'JOINED' AS joined
         FROM group_members m JOIN profiles u ON u.id = m.user_id {WITH_FRIENDSHIP}
         WHERE m.group_id = $2 AND (m.status = 'JOINED' OR $3 AND m.withdrawn_at IS NULL)
           AND u.deletion_requested_at IS NULL AND NOT is_blocked($1, u.id)
         ORDER BY lower(u.display_name), u.id"
    );
    let rows =
        sqlx::query(AssertSqlSafe(sql)).bind(viewer).bind(group).bind(is_owner).fetch_all(&mut *db).await?;
    let (mut members, mut invited) = (Vec::<Person>::new(), Vec::new());
    for row in &rows {
        let found = person(row, viewer)?;
        if row.try_get("joined")? { members.push(found) } else { invited.push(found) }
    }
    // A block between the owner and a member ends the membership, so a member always sees the owner.
    let owner = members.iter().find(|member| member.user.id == owner_id).ok_or(ApiError::NotFound)?;
    Ok(GroupDetail {
        id: group,
        name,
        owner: owner.user.clone(),
        is_owner,
        members,
        invited,
        challenges: challenges::of_group(db, viewer, group, is_owner).await?,
        events: events::of_group(db, viewer, group, is_owner).await?,
    })
}

async fn posts(
    State(app): State<App>,
    Member(viewer): Member,
    Path(group): Path<Uuid>,
    query: Result<Query<PageQuery>, QueryRejection>,
) -> Result<Json<Page<Post>>, ApiError> {
    let window = Window::new(query)?;
    if !is_member(&mut *app.db.acquire().await?, viewer, group).await? {
        return Err(ApiError::NotFound);
    }
    let rows: Vec<(Uuid, i64)> = sqlx::query_as(
        "SELECT p.id, (extract(epoch FROM p.published_at) * 1000000)::bigint FROM posts p
         WHERE p.group_id = $2 AND p.visibility = 'SELECTED_GROUP'
           AND (p.published_at, p.id) < (
             COALESCE(timestamptz 'epoch' + $3::bigint * interval '1 microsecond', 'infinity'),
             COALESCE($4::uuid, 'ffffffff-ffff-ffff-ffff-ffffffffffff'))
           AND can_view_post($1, p.id)
           AND NOT EXISTS (SELECT 1 FROM hidden_posts h WHERE h.user_id = $1 AND h.post_id = p.id)
         ORDER BY p.published_at DESC, p.id DESC LIMIT $5",
    )
    .bind(viewer)
    .bind(group)
    .bind(window.micros)
    .bind(window.id)
    .bind(window.limit + 1)
    .fetch_all(&app.db)
    .await?;
    let mut found: Vec<Cursor> = rows.into_iter().map(|(id, micros)| Cursor { micros, id }).collect();
    let next_cursor = window.cut(&mut found, |place| *place);
    let ids: Vec<Uuid> = found.iter().map(|place| place.id).collect();
    Ok(Json(Page { items: assemble(&app.db, viewer, &ids).await?, next_cursor }))
}

async fn is_member(db: &mut PgConnection, person: Uuid, group: Uuid) -> Result<bool, ApiError> {
    Ok(sqlx::query_scalar("SELECT is_group_member($2, $1)").bind(person).bind(group).fetch_one(db).await?)
}

// Locks (G1): people by ID first, then groups by ID, then everything else

/// Locks the rows of active people and answers with those that were found.
async fn lock_people(db: &mut PgConnection, people: &[Uuid]) -> Result<Vec<Uuid>, ApiError> {
    Ok(sqlx::query_scalar(
        "SELECT id FROM profiles WHERE id = ANY($1) AND deletion_requested_at IS NULL
         ORDER BY id FOR NO KEY UPDATE",
    )
    .bind(people)
    .fetch_all(db)
    .await?)
}

async fn lock_group(db: &mut PgConnection, group: Uuid) -> Result<Uuid, ApiError> {
    sqlx::query_scalar("SELECT owner_id FROM groups WHERE id = $1 FOR UPDATE")
        .bind(group)
        .fetch_optional(db)
        .await?
        .ok_or(ApiError::NotFound)
}

/// Locks the group and answers with its owner, or 404 for someone who is not in it. Every change of what a group
/// holds starts with this, except publishing a post, which locks only the membership of its author.
pub async fn enter(db: &mut PgConnection, viewer: Uuid, group: Uuid) -> Result<Uuid, ApiError> {
    let owner = lock_group(db, group).await?;
    // A new statement, so that it sees what the previous holder of the lock did.
    if is_member(db, viewer, group).await? { Ok(owner) } else { Err(ApiError::NotFound) }
}

/// For the owner. Another member gets 403.
async fn enter_as_owner(db: &mut PgConnection, viewer: Uuid, group: Uuid) -> Result<(), ApiError> {
    if enter(db, viewer, group).await? == viewer { Ok(()) } else { Err(ApiError::Forbidden) }
}

async fn count(db: &mut PgConnection, sql: &'static str, id: Uuid) -> Result<i64, ApiError> {
    Ok(sqlx::query_scalar(sql).bind(id).fetch_one(db).await?)
}

async fn owned_by(db: &mut PgConnection, person: Uuid) -> Result<i64, ApiError> {
    count(db, "SELECT count(*) FROM groups WHERE owner_id = $1", person).await
}

async fn require_room_for_a_group(db: &mut PgConnection, person: Uuid) -> Result<(), ApiError> {
    let joined = "SELECT count(*) FROM group_members WHERE user_id = $1 AND status = 'JOINED'";
    if count(db, joined, person).await? >= MAX_JOINED {
        return Err(ApiError::ConflictIn("groups", "limit"));
    }
    Ok(())
}

// The group

async fn create(
    State(app): State<App>,
    Member(viewer): Member,
    body: Result<Json<CreateGroupBody>, JsonRejection>,
) -> Result<(StatusCode, Json<GroupDetail>), ApiError> {
    app.limits.check(viewer, Limit::GroupItem)?;
    let Json(body) = body?;
    let name = group_name(&body.name)?;
    let mut tx = app.db.begin().await?;
    if lock_people(&mut tx, &[viewer]).await?.is_empty() {
        return Err(ApiError::Unauthenticated);
    }
    let mine: Option<bool> = sqlx::query_scalar("SELECT owner_id = $2 FROM groups WHERE id = $1")
        .bind(body.id)
        .bind(viewer)
        .fetch_optional(&mut *tx)
        .await?;
    if mine != Some(true) {
        if owned_by(&mut tx, viewer).await? >= MAX_OWNED {
            return Err(ApiError::ConflictIn("group", "limit"));
        }
        require_room_for_a_group(&mut tx, viewer).await?;
        // Posts stay bound to a group that is gone. The same ID again would open them to new people.
        let created = sqlx::query(
            "INSERT INTO groups (id, owner_id, name) SELECT $1, $2, $3
             WHERE NOT EXISTS (SELECT 1 FROM posts WHERE group_id = $1) ON CONFLICT (id) DO NOTHING",
        )
        .bind(body.id)
        .bind(viewer)
        .bind(name)
        .execute(&mut *tx)
        .await?
        .rows_affected();
        if created == 0 {
            return Err(ApiError::Conflict);
        }
        sqlx::query(
            "INSERT INTO group_members (group_id, user_id, status, joined_at) VALUES ($1, $2, 'JOINED', now())",
        )
        .bind(body.id)
        .bind(viewer)
        .execute(&mut *tx)
        .await?;
    }
    let group = detail(&mut tx, viewer, body.id).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(group)))
}

async fn rename(
    State(app): State<App>,
    Member(viewer): Member,
    Path(group): Path<Uuid>,
    body: Result<Json<GroupNameBody>, JsonRejection>,
) -> Result<Json<GroupDetail>, ApiError> {
    let Json(body) = body?;
    let name = group_name(&body.name)?;
    let mut tx = app.db.begin().await?;
    enter_as_owner(&mut tx, viewer, group).await?;
    sqlx::query("UPDATE groups SET name = $2, updated_at = now() WHERE id = $1")
        .bind(group)
        .bind(name)
        .execute(&mut *tx)
        .await?;
    let group = detail(&mut tx, viewer, group).await?;
    tx.commit().await?;
    Ok(Json(group))
}

async fn remove_group(
    State(app): State<App>,
    Member(viewer): Member,
    Path(group): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    let mut tx = app.db.begin().await?;
    enter_as_owner(&mut tx, viewer, group).await?;
    delete_group(&mut tx, group).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn hand_over(
    State(app): State<App>,
    Member(viewer): Member,
    Path((group, other)): Path<(Uuid, Uuid)>,
) -> Result<Json<GroupDetail>, ApiError> {
    let mut tx = app.db.begin().await?;
    lock_people(&mut tx, &[viewer, other]).await?;
    enter_as_owner(&mut tx, viewer, group).await?;
    if !is_member(&mut tx, other, group).await? {
        return Err(ApiError::NotFound);
    }
    if other != viewer {
        // Not `group`/`limit`, which would tell how many groups someone else owns.
        if owned_by(&mut tx, other).await? >= MAX_OWNED {
            return Err(ApiError::ConflictIn("userId", "cannotOwn"));
        }
        give_to(&mut tx, group, viewer, other).await?;
    }
    let group = detail(&mut tx, viewer, group).await?;
    tx.commit().await?;
    Ok(Json(group))
}

async fn give_to(db: &mut PgConnection, group: Uuid, from: Uuid, to: Uuid) -> Result<(), ApiError> {
    sqlx::query("UPDATE groups SET owner_id = $2, updated_at = now() WHERE id = $1")
        .bind(group)
        .bind(to)
        .execute(&mut *db)
        .await?;
    // They came from the friends of the earlier owner. If only the open ones went, the rest would show who declined.
    sqlx::query("DELETE FROM group_members WHERE group_id = $1 AND status <> 'JOINED'")
        .bind(group)
        .execute(&mut *db)
        .await?;
    let apart: Vec<Uuid> = sqlx::query_scalar(
        "SELECT user_id FROM group_members WHERE group_id = $1 AND is_blocked(user_id, $2) ORDER BY user_id",
    )
    .bind(group)
    .bind(to)
    .fetch_all(&mut *db)
    .await?;
    for member in apart {
        remove_member(db, group, member).await?;
    }
    notify(db, Kind::GroupOwner, from, group, &[to]).await
}

// Members

async fn invite(
    State(app): State<App>,
    Member(viewer): Member,
    Path((group, other)): Path<(Uuid, Uuid)>,
) -> Result<Json<GroupDetail>, ApiError> {
    app.limits.check(viewer, Limit::GroupInvite)?;
    let mut tx = app.db.begin().await?;
    let active = lock_people(&mut tx, &[viewer, other]).await?;
    enter_as_owner(&mut tx, viewer, group).await?;
    let is_friend: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM friendships WHERE status = 'ACCEPTED'
           AND user_low = LEAST($1, $2) AND user_high = GREATEST($1, $2)) AND NOT is_blocked($1, $2)",
    )
    .bind(viewer)
    .bind(other)
    .fetch_one(&mut *tx)
    .await?;
    if !active.contains(&other) || !is_friend {
        return Err(ApiError::NotFound);
    }
    let withdrawn: Option<bool> = sqlx::query_scalar(
        "SELECT withdrawn_at IS NOT NULL FROM group_members WHERE group_id = $1 AND user_id = $2",
    )
    .bind(group)
    .bind(other)
    .fetch_optional(&mut *tx)
    .await?;
    if withdrawn != Some(false) {
        let people = "SELECT count(*) FROM group_members WHERE group_id = $1 AND withdrawn_at IS NULL";
        if count(&mut tx, people, group).await? >= MAX_PEOPLE {
            return Err(ApiError::ConflictIn("members", "limit"));
        }
        if withdrawn.is_some() {
            // Stays declined, which only the person who declined could notice, by receiving nothing. The time stays
            // too, so that asking again does not make the silence longer.
            sqlx::query("UPDATE group_members SET withdrawn_at = NULL WHERE group_id = $1 AND user_id = $2")
                .bind(group)
                .bind(other)
                .execute(&mut *tx)
                .await?;
        } else {
            sqlx::query("INSERT INTO group_members (group_id, user_id, status) VALUES ($1, $2, 'INVITED')")
                .bind(group)
                .bind(other)
                .execute(&mut *tx)
                .await?;
            notify(&mut tx, Kind::GroupInvite, viewer, group, &[other]).await?;
        }
    }
    let group = detail(&mut tx, viewer, group).await?;
    tx.commit().await?;
    Ok(Json(group))
}

/// Takes back an invitation, or removes a member.
async fn remove(
    State(app): State<App>,
    Member(viewer): Member,
    Path((group, other)): Path<(Uuid, Uuid)>,
) -> Result<Json<GroupDetail>, ApiError> {
    let mut tx = app.db.begin().await?;
    enter_as_owner(&mut tx, viewer, group).await?;
    if other == viewer {
        return Err(OWNER);
    }
    match status(&mut tx, group, other).await?.as_deref() {
        Some("JOINED") => remove_member(&mut tx, group, other).await?,
        Some("INVITED") => {
            sqlx::query("DELETE FROM group_members WHERE group_id = $1 AND user_id = $2")
                .bind(group)
                .bind(other)
                .execute(&mut *tx)
                .await?;
        }
        Some(_) => {
            sqlx::query(
                "UPDATE group_members SET withdrawn_at = COALESCE(withdrawn_at, now())
                 WHERE group_id = $1 AND user_id = $2",
            )
            .bind(group)
            .bind(other)
            .execute(&mut *tx)
            .await?;
        }
        None => {}
    }
    let group = detail(&mut tx, viewer, group).await?;
    tx.commit().await?;
    Ok(Json(group))
}

async fn status(db: &mut PgConnection, group: Uuid, person: Uuid) -> Result<Option<String>, ApiError> {
    Ok(sqlx::query_scalar("SELECT status FROM group_members WHERE group_id = $1 AND user_id = $2")
        .bind(group)
        .bind(person)
        .fetch_optional(db)
        .await?)
}

/// What an invited person sees of the group's row about them. Nothing after the owner took the invitation back.
async fn own_invitation(
    db: &mut PgConnection,
    viewer: Uuid,
    group: Uuid,
) -> Result<(Uuid, String), ApiError> {
    let owner: Uuid = sqlx::query_scalar("SELECT owner_id FROM groups WHERE id = $1")
        .bind(group)
        .fetch_optional(&mut *db)
        .await?
        .ok_or(ApiError::NotFound)?;
    lock_people(db, &[viewer, owner]).await?;
    // Handing over deletes all invitations, so an owner who changed in between gives 404 below.
    let owner = lock_group(db, group).await?;
    let status: Option<String> = sqlx::query_scalar(
        "SELECT status FROM group_members WHERE group_id = $1 AND user_id = $2 AND withdrawn_at IS NULL",
    )
    .bind(group)
    .bind(viewer)
    .fetch_optional(db)
    .await?;
    Ok((owner, status.ok_or(ApiError::NotFound)?))
}

/// Works on a declined invitation too, because a wrong tap must not last for 30 days.
async fn accept(
    State(app): State<App>,
    Member(viewer): Member,
    Path(group): Path<Uuid>,
) -> Result<Json<GroupDetail>, ApiError> {
    let mut tx = app.db.begin().await?;
    let (owner, status) = own_invitation(&mut tx, viewer, group).await?;
    if status != "JOINED" {
        require_room_for_a_group(&mut tx, viewer).await?;
        sqlx::query(
            "UPDATE group_members SET status = 'JOINED', joined_at = now() WHERE group_id = $1 AND user_id = $2",
        )
        .bind(group)
        .bind(viewer)
        .execute(&mut *tx)
        .await?;
        notify(&mut tx, Kind::GroupJoined, viewer, group, &[owner]).await?;
    }
    let group = detail(&mut tx, viewer, group).await?;
    tx.commit().await?;
    Ok(Json(group))
}

/// The owner is not told (G2).
async fn decline(
    State(app): State<App>,
    Member(viewer): Member,
    Path(group): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    let mut tx = app.db.begin().await?;
    if own_invitation(&mut tx, viewer, group).await?.1 == "JOINED" {
        return Err(ApiError::NotFound);
    }
    sqlx::query("UPDATE group_members SET status = 'DECLINED' WHERE group_id = $1 AND user_id = $2")
        .bind(group)
        .bind(viewer)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn leave(
    State(app): State<App>,
    Member(viewer): Member,
    Path(group): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    let mut tx = app.db.begin().await?;
    match enter(&mut tx, viewer, group).await {
        Ok(owner) if owner == viewer => return Err(OWNER),
        Ok(_) => remove_member(&mut tx, group, viewer).await?,
        Err(ApiError::NotFound) => {}
        Err(error) => return Err(error),
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

// Ends. The caller holds the lock of the group, or gets it here in the right order.

/// The only way out of a group (G4). Who leaves takes along everything they made there.
async fn remove_member(db: &mut PgConnection, group: Uuid, person: Uuid) -> Result<(), ApiError> {
    // First, because it waits for a post that is being published. The next statement then sees that post.
    sqlx::query("DELETE FROM group_members WHERE group_id = $1 AND user_id = $2")
        .bind(group)
        .bind(person)
        .execute(&mut *db)
        .await?;
    events::delete_of(db, person, Some(group), None).await?;
    for sql in [
        "UPDATE posts SET visibility = 'ONLY_ME', privacy_revision = privacy_revision + 1, updated_at = now()
         WHERE group_id = $1 AND author_id = $2 AND visibility = 'SELECTED_GROUP'",
        "DELETE FROM challenges WHERE group_id = $1 AND creator_id = $2",
        "DELETE FROM challenge_numbers n USING challenges c
         WHERE c.id = n.challenge_id AND c.group_id = $1 AND n.user_id = $2",
        "DELETE FROM event_answers a USING group_events e
         WHERE e.id = a.event_id AND e.group_id = $1 AND a.user_id = $2",
    ] {
        sqlx::query(sql).bind(group).bind(person).execute(&mut *db).await?;
    }
    Ok(())
}

/// Each person keeps their own posts, visible only to them (G5).
pub(crate) async fn delete_group(db: &mut PgConnection, group: Uuid) -> Result<(), ApiError> {
    for sql in [
        "DELETE FROM group_members WHERE group_id = $1",
        "UPDATE posts SET visibility = 'ONLY_ME', privacy_revision = privacy_revision + 1, updated_at = now()
         WHERE group_id = $1 AND visibility = 'SELECTED_GROUP'",
        "DELETE FROM groups WHERE id = $1",
    ] {
        sqlx::query(sql).bind(group).execute(&mut *db).await?;
    }
    enqueue(db, &Job::EraseGroup(group), Duration::ZERO).await
}

/// When an account is deleted (G8): its groups end, and it leaves the others.
pub(crate) async fn leave_all(db: &mut PgConnection, person: Uuid) -> Result<(), ApiError> {
    let groups: Vec<(Uuid, bool)> = sqlx::query_as(
        "SELECT id, owner_id = $1 FROM groups
         WHERE id IN (SELECT group_id FROM group_members WHERE user_id = $1) ORDER BY id FOR UPDATE",
    )
    .bind(person)
    .fetch_all(&mut *db)
    .await?;
    for (group, is_owner) in groups {
        if is_owner { delete_group(db, group).await? } else { remove_member(db, group, person).await? }
    }
    Ok(())
}

/// Invitations need a friendship (G3). Someone who has joined stays.
pub(crate) async fn end_invitations(db: &mut PgConnection, one: Uuid, other: Uuid) -> Result<(), ApiError> {
    sqlx::query(
        "DELETE FROM group_members m USING groups g WHERE g.id = m.group_id AND m.status <> 'JOINED'
           AND ((g.owner_id = $1 AND m.user_id = $2) OR (g.owner_id = $2 AND m.user_id = $1))",
    )
    .bind(one)
    .bind(other)
    .execute(db)
    .await?;
    Ok(())
}

/// A block ends memberships in each other's groups. In the groups of others both stay and no longer see each other,
/// so numbers and answers go that their owner could not reach any more (G6).
pub(crate) async fn separate(db: &mut PgConnection, one: Uuid, other: Uuid) -> Result<(), ApiError> {
    let shared: Vec<(Uuid, Uuid)> = sqlx::query_as(
        "SELECT id, owner_id FROM groups g
         WHERE EXISTS (SELECT 1 FROM group_members WHERE group_id = g.id AND user_id = $1 AND status = 'JOINED')
           AND EXISTS (SELECT 1 FROM group_members WHERE group_id = g.id AND user_id = $2 AND status = 'JOINED')
         ORDER BY id FOR UPDATE",
    )
    .bind(one)
    .bind(other)
    .fetch_all(&mut *db)
    .await?;
    for (group, owner) in shared {
        if owner == one {
            remove_member(db, group, other).await?;
        } else if owner == other {
            remove_member(db, group, one).await?;
        }
    }
    for sql in [
        "DELETE FROM challenge_numbers n USING challenges c WHERE c.id = n.challenge_id
           AND ((c.creator_id = $1 AND n.user_id = $2) OR (c.creator_id = $2 AND n.user_id = $1))",
        "DELETE FROM event_answers a USING group_events e WHERE e.id = a.event_id
           AND ((e.creator_id = $1 AND a.user_id = $2) OR (e.creator_id = $2 AND a.user_id = $1))",
    ] {
        sqlx::query(sql).bind(one).bind(other).execute(&mut *db).await?;
    }
    Ok(())
}

/// For publishing a post, or opening it to its group again. Leaving waits until the caller's transaction has ended.
pub(crate) async fn hold_membership(
    db: &mut PgConnection,
    person: Uuid,
    group: Uuid,
) -> Result<(), ApiError> {
    let found: Option<i32> = sqlx::query_scalar(
        "SELECT 1 FROM group_members WHERE group_id = $1 AND user_id = $2 AND status = 'JOINED' FOR SHARE",
    )
    .bind(group)
    .bind(person)
    .fetch_optional(db)
    .await?;
    found.map(|_| ()).ok_or(ApiError::Invalid("groupId", "notMember"))
}

/// Everybody in the group but `person`, for a notification.
pub(crate) async fn others(db: &mut PgConnection, group: Uuid, person: Uuid) -> Result<Vec<Uuid>, ApiError> {
    Ok(sqlx::query_scalar(
        "SELECT user_id FROM group_members WHERE group_id = $1 AND user_id <> $2 AND status = 'JOINED'",
    )
    .bind(group)
    .bind(person)
    .fetch_all(db)
    .await?)
}
