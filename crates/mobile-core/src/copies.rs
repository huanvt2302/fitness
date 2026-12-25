//! Copies of what others shared: the first feed page, the groups and the saved pictures. Without the server the phone cannot
//! know whether access has ended, so they are deleted 7 days after the server last confirmed it. One's own posts
//! and pictures are exempt.

use fitness_contracts::{Page, Post};
use serde::Serialize;
use sqlx::{Sqlite, SqliteConnection, Transaction};

use crate::{Account, Clock, CoreError, Storage, core::locked, files};

/// The key of the first feed page in `social_cache`.
pub const FEED: &str = "feed";
const MAX_AGE_MS: i64 = 7 * 24 * 60 * 60 * 1000;
/// Phones correct their clock by small steps. After a longer step back it is unknown how much time has passed.
const STEP_BACK_MS: i64 = 5 * 60 * 1000;

/// The two clocks of the phone at one moment.
#[derive(Clone, Copy)]
struct Reading {
    wall_ms: i64,
    mono_ms: i64,
}

impl Reading {
    fn now(clock: &dyn Clock) -> Self {
        Self { wall_ms: clock.wall_ms(), mono_ms: i64::try_from(clock.mono_ms()).unwrap_or(i64::MAX) }
    }

    /// The time since `last`, rather too long than too short.
    fn since(self, last: Self) -> i64 {
        if self.wall_ms.saturating_add(STEP_BACK_MS) < last.wall_ms {
            return MAX_AGE_MS;
        }
        // The running time begins again at zero when the phone restarts.
        let start = if self.mono_ms >= last.mono_ms { last.mono_ms } else { 0 };
        (self.mono_ms - start).max(self.wall_ms.saturating_sub(last.wall_ms))
    }
}

/// Locks the database for writing, so that changes and readings of the clocks happen one after the other.
async fn begin(storage: &Storage) -> Result<Transaction<'static, Sqlite>, CoreError> {
    Ok(storage.writer().begin_with("BEGIN IMMEDIATE").await?)
}

/// A counter of the time that has passed. It never goes back.
async fn age(tx: &mut SqliteConnection, clock: &dyn Clock) -> Result<i64, CoreError> {
    let last: Option<(i64, i64, i64)> =
        sqlx::query_as("SELECT age_ms, wall_ms, mono_ms FROM copy_clock").fetch_optional(&mut *tx).await?;
    let now = Reading::now(clock);
    let age = last.map_or(0, |(age, wall_ms, mono_ms)| {
        i64::saturating_add(age, now.since(Reading { wall_ms, mono_ms }))
    });
    sqlx::query("INSERT OR REPLACE INTO copy_clock (id, age_ms, wall_ms, mono_ms) VALUES (1, ?1, ?2, ?3)")
        .bind(age)
        .bind(now.wall_ms)
        .bind(now.mono_ms)
        .execute(tx)
        .await?;
    Ok(age)
}

/// Saves what the server has just sent: the first feed page, or something about groups.
pub async fn save(
    account: &Account,
    clock: &dyn Clock,
    key: &str,
    value: &impl Serialize,
) -> Result<(), CoreError> {
    let text = to_text(value)?;
    let mut tx = begin(&account.storage).await?;
    let age = age(&mut tx, clock).await?;
    sqlx::query(
        "INSERT OR REPLACE INTO social_cache (key, value_json, saved_at_ms, confirmed_age_ms)
         VALUES (?1, ?2, ?3, ?4)",
    )
    .bind(key)
    .bind(text)
    .bind(clock.wall_ms())
    .bind(age)
    .execute(&mut *tx)
    .await?;
    Ok(tx.commit().await?)
}

/// Changes the saved page. This confirms nothing, so its times stay.
pub async fn change_feed(account: &Account, change: impl FnOnce(&mut Vec<Post>)) -> Result<(), CoreError> {
    let mut tx = begin(&account.storage).await?;
    let text: Option<String> = sqlx::query_scalar("SELECT value_json FROM social_cache WHERE key = ?1")
        .bind(FEED)
        .fetch_optional(&mut *tx)
        .await?;
    let Some(mut page) = text.and_then(|text| serde_json::from_str::<Page<Post>>(&text).ok()) else {
        return Ok(());
    };
    let before = page.clone();
    change(&mut page.items);
    if page != before {
        write_feed(&mut tx, &page).await?;
    }
    Ok(tx.commit().await?)
}

async fn write_feed(tx: &mut SqliteConnection, page: &Page<Post>) -> Result<(), CoreError> {
    sqlx::query("UPDATE social_cache SET value_json = ?2 WHERE key = ?1")
        .bind(FEED)
        .bind(to_text(page)?)
        .execute(tx)
        .await?;
    Ok(())
}

fn to_text(page: &impl Serialize) -> Result<String, CoreError> {
    serde_json::to_string(page).map_err(|_| CoreError::Corrupt("copy"))
}

/// Call when the server has just permitted a picture. `write` saves its file, if that is still to be done, in one
/// step with its time.
pub async fn confirm_picture(
    account: &Account,
    clock: &dyn Clock,
    name: &str,
    own: bool,
    write: impl FnOnce() -> std::io::Result<()>,
) -> Result<(), CoreError> {
    let mut tx = begin(&account.storage).await?;
    let age = age(&mut tx, clock).await?;
    // It is not always known whose post it is, but a post never changes its author.
    sqlx::query(
        "INSERT INTO saved_pictures (name, confirmed_age_ms, own) VALUES (?1, ?2, ?3)
         ON CONFLICT (name) DO UPDATE SET confirmed_age_ms = ?2, own = MAX(own, ?3)",
    )
    .bind(name)
    .bind(age)
    .bind(own)
    .execute(&mut *tx)
    .await?;
    write()?;
    Ok(tx.commit().await?)
}

/// Deletes the copies whose time is over. Call before a copy is shown without the server.
pub async fn delete_expired(account: &Account, clock: &dyn Clock) -> Result<(), CoreError> {
    let mut tx = begin(&account.storage).await?;
    let limit = age(&mut tx, clock).await?.saturating_sub(MAX_AGE_MS);
    let mut deleted = trim_feed(&mut tx, account, limit).await?;
    // Also one's own groups, because they hold other people.
    deleted |= sqlx::query(
        "DELETE FROM social_cache WHERE (key = 'groups' OR key GLOB 'group *')
           AND (confirmed_age_ms IS NULL OR confirmed_age_ms <= ?1)",
    )
    .bind(limit)
    .execute(&mut *tx)
    .await?
    .rows_affected()
        > 0;
    deleted |= sqlx::query("DELETE FROM saved_pictures WHERE own = 0 AND confirmed_age_ms <= ?1")
        .bind(limit)
        .execute(&mut *tx)
        .await?
        .rows_affected()
        > 0;
    let mut kept: Vec<String> =
        sqlx::query_scalar("SELECT name FROM saved_pictures").fetch_all(&mut *tx).await?;
    for file in files::list(&account.pictures())? {
        let name = file.file_name();
        if let Some(index) = kept.iter().position(|kept| name == kept.as_str()) {
            kept.swap_remove(index);
        } else {
            files::remove(&file.path())?;
        }
    }
    // The files of the others are gone, for example to make room.
    for name in kept {
        sqlx::query("DELETE FROM saved_pictures WHERE name = ?1").bind(name).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    if deleted {
        account.storage.empty_journal().await;
    }
    Ok(())
}

async fn trim_feed(tx: &mut SqliteConnection, account: &Account, limit: i64) -> Result<bool, CoreError> {
    let text: Option<String> = sqlx::query_scalar(
        "SELECT value_json FROM social_cache
         WHERE key = ?1 AND (confirmed_age_ms IS NULL OR confirmed_age_ms <= ?2)",
    )
    .bind(FEED)
    .bind(limit)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(text) = text else { return Ok(false) };
    if let Ok(mut page) = serde_json::from_str::<Page<Post>>(&text) {
        let all = page.items.len();
        page.items.retain(|post| post.author.id == account.id);
        if page.items.len() == all {
            return Ok(false);
        }
        if !page.items.is_empty() {
            write_feed(tx, &page).await?;
            return Ok(true);
        }
    }
    // An empty page would say that there are no posts.
    sqlx::query("DELETE FROM social_cache WHERE key = ?1").bind(FEED).execute(tx).await?;
    Ok(true)
}

impl Account {
    /// Remembers which posts are one's own. The address of a picture does not say it.
    pub(crate) fn note_own<'a>(&self, posts: impl IntoIterator<Item = &'a Post>) {
        let own = posts.into_iter().filter(|post| post.author.id == self.id).map(|post| post.id);
        locked(&self.own_posts).extend(own);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: i64 = 24 * 60 * 60 * 1000;
    const LAST: Reading = Reading { wall_ms: 100 * DAY, mono_ms: 3 * DAY };

    fn since(wall_ms: i64, mono_ms: i64) -> i64 {
        Reading { wall_ms, mono_ms }.since(LAST)
    }

    #[test]
    fn the_longer_of_the_two_clocks_counts() {
        assert_eq!(since(101 * DAY, 4 * DAY), DAY);
        assert_eq!(since(100 * DAY, 4 * DAY), DAY);
        assert_eq!(since(102 * DAY, 4 * DAY), 2 * DAY);
        assert_eq!(since(100 * DAY, 3 * DAY), 0);
        // After a restart.
        assert_eq!(since(102 * DAY, DAY), 2 * DAY);
        assert_eq!(since(100 * DAY, DAY), DAY);
    }

    #[test]
    fn a_step_back_ends_every_copy() {
        assert_eq!(since(100 * DAY - STEP_BACK_MS, 3 * DAY + 5), 5);
        assert_eq!(since(100 * DAY - STEP_BACK_MS - 1, 3 * DAY + 5), MAX_AGE_MS);
        assert_eq!(since(0, 0), MAX_AGE_MS);
        assert_eq!(since(i64::MIN, i64::MAX), MAX_AGE_MS);
        assert_eq!(since(i64::MAX, 0), i64::MAX - LAST.wall_ms);
    }
}
