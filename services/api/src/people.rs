//! Finding people, friend requests, friends, close friends, blocks and invite codes.

use std::time::Duration;

use axum::{
    Json, Router,
    extract::{
        Query, State,
        rejection::{JsonRejection, QueryRejection},
    },
    http::{StatusCode, header},
    response::IntoResponse,
    routing::{delete, get, post, put},
};
use fitness_contracts::{
    Invite, InviteCodeRequest, Page, PeopleFilter, Person, Relationship, RelationshipKind, UserProfile,
    rest::MediaLink,
};
use fitness_domain::social::{INVITE_ALPHABET, INVITE_CODE_CHARS, invite_code, search_prefix};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use sqlx::{AssertSqlSafe, PgConnection, Postgres, Row, Transaction, postgres::PgRow};
use uuid::Uuid;

use crate::{
    App,
    error::ApiError,
    groups,
    limits::Limit,
    notifications::{Kind, notify},
    shared::{CARD, Cursor, MAX_PAGE_SIZE, Member, PAGE_SIZE, Path, activities, card},
};

const SEARCH_RESULTS: i64 = 20;
const OPEN_INVITES: i64 = 10;
const LINK_VALID: Duration = Duration::from_secs(60);

/// Columns for [`relationship`]. `$1` is the viewer, `u` the other person and `f` their friendship row.
pub(crate) const RELATION: &str = "f.status AS rel_status, f.requested_by = $1 AS rel_mine, \
    f.withdrawn_at IS NOT NULL AS rel_withdrawn, \
    EXISTS (SELECT 1 FROM close_friends c WHERE c.owner_id = $1 AND c.member_id = u.id) AS rel_close, \
    EXISTS (SELECT 1 FROM blocked_users b WHERE b.blocker_id = $1 AND b.blocked_id = u.id) AS rel_blocked";
pub(crate) const WITH_FRIENDSHIP: &str =
    "LEFT JOIN friendships f ON f.user_low = LEAST($1, u.id) AND f.user_high = GREATEST($1, u.id)";
/// The people `$1` has any friendship row with.
const LINKED: &str = "friendships f JOIN profiles u \
    ON u.id = CASE WHEN f.user_low = $1 THEN f.user_high ELSE f.user_low END AND $1 IN (f.user_low, f.user_high)";

pub fn routes() -> Router<App> {
    Router::new()
        .route("/users", get(search))
        .route("/users/{id}", get(profile))
        .route("/users/{id}/avatar", get(avatar))
        .route("/people", get(list))
        .route("/friend-requests/{id}", post(ask).delete(cancel))
        .route("/friend-requests/{id}/accept", post(accept))
        .route("/friend-requests/{id}/decline", post(decline))
        .route("/friends/{id}", delete(unfriend))
        .route("/close-friends/{id}", put(add_close).delete(remove_close))
        .route("/blocks/{id}", put(block).delete(unblock))
        .route("/invites", post(create_invite).delete(cancel_invites))
        .route("/invites/accept", post(accept_invite))
}

// Finding and viewing

#[derive(Deserialize)]
struct SearchQuery {
    query: String,
}

async fn search(
    State(app): State<App>,
    Member(viewer): Member,
    query: Result<Query<SearchQuery>, QueryRejection>,
) -> Result<Json<Vec<Person>>, ApiError> {
    app.limits.check(viewer, Limit::Search)?;
    let Query(SearchQuery { query }) = query.map_err(|_| ApiError::Malformed)?;
    // `_` is allowed in usernames and would match any character here.
    let pattern = search_prefix(&query)?.replace('_', "\\_") + "%";
    let sql = format!(
        "SELECT {CARD}, {RELATION} FROM profiles u {WITH_FRIENDSHIP}
         WHERE u.username LIKE $2 AND u.id <> $1 AND u.searchable AND u.deletion_requested_at IS NULL
           AND NOT is_blocked($1, u.id)
         ORDER BY u.username LIMIT $3"
    );
    let rows = sqlx::query(AssertSqlSafe(sql))
        .bind(viewer)
        .bind(pattern)
        .bind(SEARCH_RESULTS)
        .fetch_all(&app.db)
        .await?;
    Ok(Json(rows.iter().map(|row| person(row, viewer)).collect::<Result<_, _>>()?))
}

async fn profile(
    State(app): State<App>,
    Member(viewer): Member,
    Path(id): Path<Uuid>,
) -> Result<Json<UserProfile>, ApiError> {
    let mut db = app.db.acquire().await?;
    Ok(Json(user_profile(&mut db, viewer, id).await?))
}

async fn user_profile(db: &mut PgConnection, viewer: Uuid, id: Uuid) -> Result<UserProfile, ApiError> {
    let sql = format!(
        "SELECT {CARD}, {RELATION}, u.bio, u.preferred_activities FROM profiles u {WITH_FRIENDSHIP}
         WHERE u.id = $2 AND u.deletion_requested_at IS NULL AND NOT is_blocked($1, $2)"
    );
    let row = sqlx::query(AssertSqlSafe(sql)).bind(viewer).bind(id).fetch_optional(db).await?;
    let row = row.ok_or(ApiError::NotFound)?;
    let Person { user, relationship } = person(&row, viewer)?;
    let mut profile = UserProfile { user, relationship, bio: None, preferred_activities: Vec::new() };
    if matches!(profile.relationship.kind, RelationshipKind::Myself | RelationshipKind::Friend) {
        profile.bio = row.try_get("bio")?;
        profile.preferred_activities = activities(&row.try_get::<Vec<String>, _>("preferred_activities")?);
    }
    Ok(profile)
}

async fn avatar(
    State(app): State<App>,
    Member(viewer): Member,
    Path(id): Path<Uuid>,
) -> Result<impl IntoResponse, ApiError> {
    let store = app.store.as_ref().ok_or(ApiError::Unavailable)?;
    let key: Option<String> = sqlx::query_scalar(
        "SELECT avatar_object_key FROM profiles
         WHERE id = $2 AND deletion_requested_at IS NULL AND NOT is_blocked($1, $2)",
    )
    .bind(viewer)
    .bind(id)
    .fetch_optional(&app.db)
    .await?
    .flatten();
    let url = store.read_url(&key.ok_or(ApiError::NotFound)?, LINK_VALID);
    let link = MediaLink { url, expires_in_seconds: LINK_VALID.as_secs() };
    Ok(([(header::CACHE_CONTROL, "no-store")], Json(link)))
}

pub(crate) fn person(row: &PgRow, viewer: Uuid) -> Result<Person, sqlx::Error> {
    let user = card(row)?;
    let relationship = relationship(row, user.id == viewer)?;
    Ok(Person { user, relationship })
}

/// The only place that turns rows into what the viewer may know about a relationship.
fn relationship(row: &PgRow, myself: bool) -> Result<Relationship, sqlx::Error> {
    let status: Option<String> = row.try_get("rel_status")?;
    let mine = row.try_get::<Option<bool>, _>("rel_mine")?.unwrap_or(false);
    let withdrawn = row.try_get::<Option<bool>, _>("rel_withdrawn")?.unwrap_or(false);
    let kind = if myself {
        RelationshipKind::Myself
    } else if row.try_get("rel_blocked")? {
        RelationshipKind::Blocked
    } else {
        match (status.as_deref(), mine) {
            (Some("ACCEPTED"), _) => RelationshipKind::Friend,
            // The sender is not told that the request was declined.
            (Some("PENDING" | "DECLINED"), true) if !withdrawn => RelationshipKind::RequestSent,
            (Some("PENDING"), false) => RelationshipKind::RequestReceived,
            _ => RelationshipKind::None,
        }
    };
    let is_close_friend = kind == RelationshipKind::Friend && row.try_get("rel_close")?;
    Ok(Relationship { kind, is_close_friend })
}

// Lists

#[derive(Deserialize)]
struct ListQuery {
    filter: PeopleFilter,
    cursor: Option<String>,
    limit: Option<i64>,
}

/// Tables, condition and time for each of one's own lists. The other person is `u`.
fn list_parts(filter: PeopleFilter) -> (String, &'static str, &'static str) {
    let friends_since = "COALESCE(f.responded_at, f.created_at)";
    let (condition, time) = match filter {
        PeopleFilter::Friends => ("f.status = 'ACCEPTED'", friends_since),
        PeopleFilter::CloseFriends => (
            "f.status = 'ACCEPTED'
             AND EXISTS (SELECT 1 FROM close_friends c WHERE c.owner_id = $1 AND c.member_id = u.id)",
            friends_since,
        ),
        PeopleFilter::Received => ("f.status = 'PENDING' AND f.requested_by <> $1", "f.created_at"),
        // Declined requests stay in place, in the same order.
        PeopleFilter::Sent => (
            "f.status IN ('PENDING', 'DECLINED') AND f.requested_by = $1 AND f.withdrawn_at IS NULL",
            "f.created_at",
        ),
        PeopleFilter::Blocked => {
            let from = format!("blocked_users k JOIN profiles u ON u.id = k.blocked_id {WITH_FRIENDSHIP}");
            return (from, "k.blocker_id = $1", "k.created_at");
        }
    };
    (LINKED.to_owned(), condition, time)
}

async fn list(
    State(app): State<App>,
    Member(viewer): Member,
    query: Result<Query<ListQuery>, QueryRejection>,
) -> Result<Json<Page<Person>>, ApiError> {
    let Query(query) = query.map_err(|_| ApiError::Malformed)?;
    let cursor = Cursor::decode(query.cursor.as_deref())?;
    let limit = query.limit.unwrap_or(PAGE_SIZE).clamp(1, MAX_PAGE_SIZE);
    let blocked = query.filter == PeopleFilter::Blocked;
    let (from, condition, time) = list_parts(query.filter);
    let sql = format!(
        "SELECT * FROM (
           SELECT {CARD}, {RELATION}, (extract(epoch FROM {time}) * 1000000)::bigint AS at
           FROM {from}
           WHERE {condition} AND u.deletion_requested_at IS NULL AND ($5 OR NOT is_blocked($1, u.id))
         ) people
         WHERE $2::bigint IS NULL OR (at, card_id) < ($2, $3)
         ORDER BY at DESC, card_id DESC LIMIT $4"
    );
    let rows = sqlx::query(AssertSqlSafe(sql))
        .bind(viewer)
        .bind(cursor.map(|c| c.micros))
        .bind(cursor.map(|c| c.id))
        .bind(limit + 1)
        .bind(blocked)
        .fetch_all(&app.db)
        .await?;
    let size = usize::try_from(limit).unwrap_or(usize::MAX);
    let mut items = rows.iter().take(size).map(|row| person(row, viewer)).collect::<Result<Vec<_>, _>>()?;
    if blocked {
        // Pictures of blocked people are refused, so the list does not offer them.
        items.iter_mut().for_each(|person| person.user.avatar_version = None);
    }
    let last = if rows.len() > size { rows.get(size - 1) } else { None };
    let next_cursor = last
        .map(|row| Ok::<_, sqlx::Error>(Cursor { micros: row.try_get("at")?, id: row.try_get("card_id")? }))
        .transpose()?
        .map(Cursor::encode);
    Ok(Json(Page { items, next_cursor }))
}

// Changing a relationship

/// Two people whose rows are locked, so that actions on the same pair run one after the other.
struct Pair {
    tx: Transaction<'static, Postgres>,
    viewer: Uuid,
    other: Uuid,
    /// The other person is active, is not the viewer, and neither blocked the other.
    visible: bool,
}

/// The friendship row, as the viewer's side of it.
struct Link {
    status: String,
    mine: bool,
    withdrawn: bool,
}

impl Pair {
    async fn lock(app: &App, viewer: Uuid, other: Uuid) -> Result<Self, ApiError> {
        Self::lock_in(app.db.begin().await?, viewer, other).await
    }

    async fn lock_in(
        mut tx: Transaction<'static, Postgres>,
        viewer: Uuid,
        other: Uuid,
    ) -> Result<Self, ApiError> {
        // The same order for both directions, otherwise two opposite requests wait for each other.
        let active: Vec<Uuid> = sqlx::query_scalar(
            "SELECT id FROM profiles WHERE id IN ($1, $2) AND deletion_requested_at IS NULL
             ORDER BY id FOR NO KEY UPDATE",
        )
        .bind(viewer)
        .bind(other)
        .fetch_all(&mut *tx)
        .await?;
        if !active.contains(&viewer) {
            return Err(ApiError::Unauthenticated);
        }
        let mut visible = viewer != other && active.contains(&other);
        if visible {
            // A new statement, so that it sees what the previous holder of the lock did.
            visible = sqlx::query_scalar("SELECT NOT is_blocked($1, $2)")
                .bind(viewer)
                .bind(other)
                .fetch_one(&mut *tx)
                .await?;
        }
        Ok(Self { tx, viewer, other, visible })
    }

    async fn lock_visible(app: &App, viewer: Uuid, other: Uuid) -> Result<Self, ApiError> {
        let pair = Self::lock(app, viewer, other).await?;
        if pair.visible { Ok(pair) } else { Err(ApiError::NotFound) }
    }

    /// Runs a statement where `$1` is the viewer and `$2` the other person.
    async fn run(&mut self, sql: &'static str) -> Result<(), ApiError> {
        sqlx::query(sql).bind(self.viewer).bind(self.other).execute(&mut *self.tx).await?;
        Ok(())
    }

    async fn is(&mut self, sql: &'static str) -> Result<bool, ApiError> {
        Ok(sqlx::query_scalar(sql).bind(self.viewer).bind(self.other).fetch_one(&mut *self.tx).await?)
    }

    async fn link(&mut self) -> Result<Option<Link>, ApiError> {
        let row: Option<(String, bool, bool)> = sqlx::query_as(
            "SELECT status, requested_by = $1, withdrawn_at IS NOT NULL FROM friendships
             WHERE user_low = LEAST($1, $2) AND user_high = GREATEST($1, $2)",
        )
        .bind(self.viewer)
        .bind(self.other)
        .fetch_optional(&mut *self.tx)
        .await?;
        Ok(row.map(|(status, mine, withdrawn)| Link { status, mine, withdrawn }))
    }

    /// Used only when both people agreed.
    async fn befriend(&mut self) -> Result<(), ApiError> {
        self.run(
            "INSERT INTO friendships (user_low, user_high, requested_by, status, responded_at)
             VALUES (LEAST($1, $2), GREATEST($1, $2), $2, 'ACCEPTED', now())
             ON CONFLICT (user_low, user_high) DO UPDATE
             SET status = 'ACCEPTED', responded_at = now(), withdrawn_at = NULL, updated_at = now()",
        )
        .await?;
        self.tell(Kind::FriendAccepted).await
    }

    /// Tells the other person about something that the viewer did.
    async fn tell(&mut self, kind: Kind) -> Result<(), ApiError> {
        notify(&mut self.tx, kind, self.viewer, self.viewer, &[self.other]).await
    }

    /// Removes the friendship or request, both close-friend marks, and open invitations to each other's groups.
    async fn separate(&mut self) -> Result<(), ApiError> {
        self.run("DELETE FROM friendships WHERE user_low = LEAST($1, $2) AND user_high = GREATEST($1, $2)")
            .await?;
        self.run(
            "DELETE FROM close_friends
             WHERE (owner_id = $1 AND member_id = $2) OR (owner_id = $2 AND member_id = $1)",
        )
        .await?;
        groups::end_invitations(&mut self.tx, self.viewer, self.other).await
    }

    /// Hides a declined request from its sender. The row stays, so that asking again does not reach the person
    /// who declined.
    async fn withdraw(&mut self) -> Result<(), ApiError> {
        self.run(
            "UPDATE friendships SET withdrawn_at = COALESCE(withdrawn_at, now()), updated_at = now()
             WHERE user_low = LEAST($1, $2) AND user_high = GREATEST($1, $2)",
        )
        .await
    }

    /// Saves, and answers with the relationship as it is now.
    async fn finish(mut self) -> Result<Json<Relationship>, ApiError> {
        let sql = format!("SELECT {RELATION} FROM profiles u {WITH_FRIENDSHIP} WHERE u.id = $2");
        let row = sqlx::query(AssertSqlSafe(sql))
            .bind(self.viewer)
            .bind(self.other)
            .fetch_one(&mut *self.tx)
            .await?;
        let now = relationship(&row, false)?;
        self.tx.commit().await?;
        Ok(Json(now))
    }
}

type Changed = Result<Json<Relationship>, ApiError>;

async fn ask(State(app): State<App>, Member(viewer): Member, Path(other): Path<Uuid>) -> Changed {
    app.limits.check(viewer, Limit::FriendRequest)?;
    let mut pair = Pair::lock_visible(&app, viewer, other).await?;
    match pair.link().await? {
        Some(link) if link.status == "ACCEPTED" => {}
        // Asking again after taking back a declined request. It stays declined, which only the recipient
        // could notice, by receiving nothing.
        Some(link) if link.mine && link.withdrawn => {
            pair.run(
                "UPDATE friendships SET withdrawn_at = NULL, created_at = now(), updated_at = now()
                 WHERE user_low = LEAST($1, $2) AND user_high = GREATEST($1, $2)",
            )
            .await?;
        }
        Some(link) if link.mine => {}
        // The other person still appears to be asking, even when the viewer declined earlier.
        Some(link) if !link.withdrawn => pair.befriend().await?,
        _ => {
            pair.separate().await?;
            pair.run(
                "INSERT INTO friendships (user_low, user_high, requested_by, status)
                 VALUES (LEAST($1, $2), GREATEST($1, $2), $1, 'PENDING')",
            )
            .await?;
            pair.tell(Kind::FriendRequest).await?;
        }
    }
    pair.finish().await
}

/// Takes back a request. Repeating it, or having nothing to take back, answers with the current state, so that
/// a sender cannot tell a pending request from a declined one.
async fn cancel(State(app): State<App>, Member(viewer): Member, Path(other): Path<Uuid>) -> Changed {
    let mut pair = Pair::lock_visible(&app, viewer, other).await?;
    match pair.link().await? {
        Some(link) if link.mine && link.status == "PENDING" => pair.separate().await?,
        Some(link) if link.mine && link.status == "DECLINED" => pair.withdraw().await?,
        _ => {}
    }
    pair.finish().await
}

async fn accept(State(app): State<App>, Member(viewer): Member, Path(other): Path<Uuid>) -> Changed {
    answer(&app, viewer, other, true).await
}

async fn decline(State(app): State<App>, Member(viewer): Member, Path(other): Path<Uuid>) -> Changed {
    answer(&app, viewer, other, false).await
}

async fn answer(app: &App, viewer: Uuid, sender: Uuid, accept: bool) -> Changed {
    let mut pair = Pair::lock_visible(app, viewer, sender).await?;
    let link = pair.link().await?.ok_or(ApiError::NotFound)?;
    match link.status.as_str() {
        "ACCEPTED" => {}
        // The sender must not learn from this whether the request was declined.
        _ if link.mine => return Err(ApiError::NotFound),
        "PENDING" if accept => pair.befriend().await?,
        "PENDING" => {
            pair.run(
                "UPDATE friendships SET status = 'DECLINED', responded_at = now(), updated_at = now()
                 WHERE user_low = LEAST($1, $2) AND user_high = GREATEST($1, $2)",
            )
            .await?;
        }
        _ => {}
    }
    pair.finish().await
}

async fn unfriend(State(app): State<App>, Member(viewer): Member, Path(other): Path<Uuid>) -> Changed {
    let mut pair = Pair::lock_visible(&app, viewer, other).await?;
    if pair.link().await?.is_some_and(|link| link.status == "ACCEPTED") {
        pair.separate().await?;
    }
    pair.finish().await
}

async fn add_close(State(app): State<App>, Member(viewer): Member, Path(other): Path<Uuid>) -> Changed {
    set_close(
        &app,
        viewer,
        other,
        "INSERT INTO close_friends (owner_id, member_id) VALUES ($1, $2) ON CONFLICT DO NOTHING",
    )
    .await
}

async fn remove_close(State(app): State<App>, Member(viewer): Member, Path(other): Path<Uuid>) -> Changed {
    set_close(&app, viewer, other, "DELETE FROM close_friends WHERE owner_id = $1 AND member_id = $2").await
}

async fn set_close(app: &App, viewer: Uuid, other: Uuid, sql: &'static str) -> Changed {
    let mut pair = Pair::lock_visible(app, viewer, other).await?;
    if pair.link().await?.is_none_or(|link| link.status != "ACCEPTED") {
        return Err(ApiError::NotFound);
    }
    pair.run(sql).await?;
    pair.finish().await
}

async fn block(State(app): State<App>, Member(viewer): Member, Path(other): Path<Uuid>) -> Changed {
    let mut pair = Pair::lock(&app, viewer, other).await?;
    let mine = "SELECT EXISTS (SELECT 1 FROM blocked_users WHERE blocker_id = $1 AND blocked_id = $2)";
    if pair.is(mine).await? {
        return Ok(Json(Relationship { kind: RelationshipKind::Blocked, is_close_friend: false }));
    }
    if !pair.visible {
        return Err(ApiError::NotFound);
    }
    match pair.link().await? {
        // Otherwise blocking and unblocking would let the sender ask the same person again.
        Some(link) if link.mine && link.status == "DECLINED" => pair.withdraw().await?,
        _ => pair.separate().await?,
    }
    groups::separate(&mut pair.tx, viewer, other).await?;
    pair.run("INSERT INTO blocked_users (blocker_id, blocked_id) VALUES ($1, $2)").await?;
    pair.finish().await
}

/// Always answers the same, so that it does not reveal a block in the other direction.
async fn unblock(State(app): State<App>, Member(viewer): Member, Path(other): Path<Uuid>) -> Changed {
    let mut pair = Pair::lock(&app, viewer, other).await?;
    pair.run("DELETE FROM blocked_users WHERE blocker_id = $1 AND blocked_id = $2").await?;
    pair.tx.commit().await?;
    Ok(Json(Relationship { kind: RelationshipKind::None, is_close_friend: false }))
}

// Invite codes

async fn create_invite(
    State(app): State<App>,
    Member(viewer): Member,
) -> Result<impl IntoResponse, ApiError> {
    app.limits.check(viewer, Limit::InviteCreate)?;
    let code = random_code()?;
    let mut tx = app.db.begin().await?;
    // Without the lock, two requests could both see nine open codes.
    let active: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM profiles WHERE id = $1 AND deletion_requested_at IS NULL FOR NO KEY UPDATE",
    )
    .bind(viewer)
    .fetch_optional(&mut *tx)
    .await?;
    active.ok_or(ApiError::Unauthenticated)?;
    let open: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM friend_invites WHERE creator_id = $1 AND used_by IS NULL AND expires_at > now()",
    )
    .bind(viewer)
    .fetch_one(&mut *tx)
    .await?;
    if open >= OPEN_INVITES {
        return Err(ApiError::ConflictIn("code", "limit"));
    }
    let expires_at_ms: i64 = sqlx::query_scalar(
        "INSERT INTO friend_invites (code_hash, creator_id, expires_at)
         VALUES ($1, $2, now() + interval '7 days')
         RETURNING (extract(epoch FROM expires_at) * 1000)::bigint",
    )
    .bind(hash(&code))
    .bind(viewer)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(([(header::CACHE_CONTROL, "no-store")], Json(Invite { code, expires_at_ms })))
}

async fn cancel_invites(State(app): State<App>, Member(viewer): Member) -> Result<StatusCode, ApiError> {
    sqlx::query("DELETE FROM friend_invites WHERE creator_id = $1 AND used_by IS NULL")
        .bind(viewer)
        .execute(&app.db)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Every code that cannot be used gets the same answer, also one that has the wrong form. The person who used
/// a code may repeat it, because the first answer can be lost.
async fn accept_invite(
    State(app): State<App>,
    Member(viewer): Member,
    body: Result<Json<InviteCodeRequest>, JsonRejection>,
) -> Result<Json<UserProfile>, ApiError> {
    app.limits.check(viewer, Limit::InviteAccept)?;
    let Json(request) = body?;
    let hash = hash(&invite_code(&request.code).map_err(|_| ApiError::NotFound)?);
    let mut tx = app.db.begin().await?;
    let creator: Uuid = sqlx::query_scalar(
        "SELECT creator_id FROM friend_invites WHERE code_hash = $1 AND expires_at > now()",
    )
    .bind(&hash)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(ApiError::NotFound)?;
    let mut pair = Pair::lock_in(tx, viewer, creator).await?;
    if !pair.visible {
        return Err(ApiError::NotFound);
    }
    // Read under the lock, because someone else may have used the code while this request waited for it.
    let used_by: Option<Uuid> =
        sqlx::query_scalar("SELECT used_by FROM friend_invites WHERE code_hash = $1 FOR UPDATE")
            .bind(&hash)
            .fetch_optional(&mut *pair.tx)
            .await?
            .ok_or(ApiError::NotFound)?;
    let friends = pair.link().await?.is_some_and(|link| link.status == "ACCEPTED");
    match used_by {
        // A code entered by a friend by mistake stays usable for someone else.
        None if friends => {}
        None => {
            sqlx::query("UPDATE friend_invites SET used_by = $2 WHERE code_hash = $1")
                .bind(&hash)
                .bind(viewer)
                .execute(&mut *pair.tx)
                .await?;
            pair.befriend().await?;
        }
        // A repeat only shows the friend again. It does not undo a removal or a block.
        Some(person) if person == viewer && friends => {}
        Some(_) => return Err(ApiError::NotFound),
    }
    let profile = user_profile(&mut pair.tx, viewer, creator).await?;
    pair.tx.commit().await?;
    Ok(Json(profile))
}

fn hash(code: &str) -> Vec<u8> {
    Sha256::digest(code.as_bytes()).to_vec()
}

fn random_code() -> Result<String, ApiError> {
    let alphabet = INVITE_ALPHABET.as_bytes();
    // Bytes above the last full round are skipped, so that every letter is equally likely.
    let usable = 256 / alphabet.len() * alphabet.len();
    let mut code = String::with_capacity(INVITE_CODE_CHARS);
    while code.len() < INVITE_CODE_CHARS {
        let mut bytes = [0u8; 32];
        getrandom::fill(&mut bytes).map_err(|_| ApiError::Storage("no random numbers".to_owned()))?;
        let letters = bytes.iter().map(|b| usize::from(*b)).filter(|b| *b < usable);
        code.extend(letters.map(|b| char::from(alphabet[b % alphabet.len()])));
    }
    code.truncate(INVITE_CODE_CHARS);
    Ok(code)
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn codes_are_valid_and_differ() {
        let codes: HashSet<String> = (0..1000).map(|_| random_code().unwrap()).collect();
        assert_eq!(codes.len(), 1000);
        assert!(codes.iter().all(|code| invite_code(code).is_ok_and(|same| same == *code)));
        let letters: HashSet<char> = codes.iter().flat_map(|code| code.chars()).collect();
        assert_eq!(letters.len(), INVITE_ALPHABET.len());
    }
}
