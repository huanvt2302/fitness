//! Small parts that several modules use.

use axum::{
    extract::{self, FromRequestParts},
    http::{Method, request::Parts},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use fitness_contracts::{ActivityKind, PostVisibility, UserCard};
use serde::de::DeserializeOwned;
use sqlx::{PgPool, Row, postgres::PgRow};
use uuid::Uuid;

use crate::{App, auth::Viewer, error::ApiError, limits::Limit};

pub const PAGE_SIZE: i64 = 20;
pub const MAX_PAGE_SIZE: i64 = 50;

/// A signed-in person with a profile that is not being deleted. Counts the request as a read or a write.
#[derive(Debug, Clone, Copy)]
pub struct Member(pub Uuid);

impl FromRequestParts<App> for Member {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, app: &App) -> Result<Self, ApiError> {
        let Viewer(id) = Viewer::from_request_parts(parts, app).await?;
        let read = matches!(parts.method, Method::GET | Method::HEAD);
        app.limits.check(id, if read { Limit::Read } else { Limit::Write })?;
        let active: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM profiles WHERE id = $1 AND deletion_requested_at IS NULL)",
        )
        .bind(id)
        .fetch_one(&app.db)
        .await?;
        if active { Ok(Self(id)) } else { Err(ApiError::Unauthenticated) }
    }
}

/// Like the one of axum, but a path with something else than an ID gets the usual kind of answer.
pub struct Path<T>(pub T);

impl<T: DeserializeOwned + Send, S: Send + Sync> FromRequestParts<S> for Path<T> {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, ApiError> {
        let path = extract::Path::from_request_parts(parts, state).await;
        path.map(|extract::Path(value)| Self(value)).map_err(|_| ApiError::Malformed)
    }
}

/// Columns for [`card`], from `profiles` under the alias `u`.
pub const CARD: &str = "u.id AS card_id, u.username AS card_username, u.display_name AS card_name, \
                        u.avatar_version AS card_avatar";

pub fn card(row: &PgRow) -> Result<UserCard, sqlx::Error> {
    Ok(UserCard {
        id: row.try_get("card_id")?,
        username: row.try_get("card_username")?,
        display_name: row.try_get("card_name")?,
        avatar_version: row.try_get("card_avatar")?,
    })
}

/// True when `viewer` may know that `person` exists: the profile is active and neither blocked the other.
/// A blocker still sees people on their own blocked list through `/people`.
pub async fn is_visible(db: &PgPool, viewer: Uuid, person: Uuid) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM profiles WHERE id = $2 AND deletion_requested_at IS NULL)
            AND NOT is_blocked($1, $2)",
    )
    .bind(viewer)
    .bind(person)
    .fetch_one(db)
    .await
}

/// A page position: a time in microseconds and an ID that breaks ties.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cursor {
    pub micros: i64,
    pub id: Uuid,
}

impl Cursor {
    #[must_use]
    pub fn encode(self) -> String {
        URL_SAFE_NO_PAD.encode(format!("{}.{}", self.micros, self.id))
    }

    pub fn decode(text: Option<&str>) -> Result<Option<Self>, ApiError> {
        let Some(text) = text else { return Ok(None) };
        let parse = || {
            let bytes = URL_SAFE_NO_PAD.decode(text).ok()?;
            let (micros, id) = std::str::from_utf8(&bytes).ok()?.split_once('.')?;
            Some(Self { micros: micros.parse().ok()?, id: id.parse().ok()? })
        };
        parse().map(Some).ok_or(ApiError::Malformed)
    }
}

#[must_use]
pub fn visibility_text(value: PostVisibility) -> &'static str {
    match value {
        PostVisibility::OnlyMe => "ONLY_ME",
        PostVisibility::Friends => "FRIENDS",
        PostVisibility::CloseFriends => "CLOSE_FRIENDS",
    }
}

/// An unknown value reads as the most private one.
#[must_use]
pub fn visibility(text: &str) -> PostVisibility {
    match text {
        "FRIENDS" => PostVisibility::Friends,
        "CLOSE_FRIENDS" => PostVisibility::CloseFriends,
        _ => PostVisibility::OnlyMe,
    }
}

/// The stored audiences that may be replaced by `value` without the current privacy revision.
#[must_use]
pub fn not_widened_by(value: PostVisibility) -> Vec<&'static str> {
    PostVisibility::ALL.into_iter().filter(|now| !value.is_wider_than(*now)).map(visibility_text).collect()
}

/// The stored audiences that `value` makes narrower.
#[must_use]
pub fn wider_than(value: PostVisibility) -> Vec<&'static str> {
    PostVisibility::ALL.into_iter().filter(|now| now.is_wider_than(value)).map(visibility_text).collect()
}

#[must_use]
pub fn activity_text(kind: ActivityKind) -> &'static str {
    fitness_domain::ActivityType::from(kind).as_str()
}

/// Leaves out values this version does not know.
#[must_use]
pub fn activities(texts: &[String]) -> Vec<ActivityKind> {
    texts.iter().filter_map(|text| fitness_domain::ActivityType::parse(text)).map(Into::into).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cursor_round_trip() {
        let cursor = Cursor { micros: 1_798_000_000_123_456, id: Uuid::from_u128(7) };
        assert_eq!(Cursor::decode(Some(&cursor.encode())).unwrap_or_default(), Some(cursor));
        for bad in ["", "x", "MS4y", "!!"] {
            assert!(Cursor::decode(Some(bad)).is_err(), "{bad}");
        }
    }
}
