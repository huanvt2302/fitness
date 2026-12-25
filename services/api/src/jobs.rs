//! Work after a commit: stored files, expired rows and account erasure.

use std::time::Duration;

use sqlx::PgConnection;
use uuid::Uuid;

use crate::error::ApiError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Job {
    /// Removes files, media rows, comments, reactions and the caption, and keeps the empty post row.
    ErasePost(Uuid),
    /// Deletes one stored file. With `only_if_unused`, only when no row names it.
    DeleteObject { key: String, only_if_unused: bool },
    /// Files and content first, then the sign-in user, then the profile.
    EraseAccount(Uuid),
}

/// Call it inside the transaction that makes the work necessary.
pub async fn enqueue(db: &mut PgConnection, job: &Job, delay: Duration) -> Result<(), ApiError> {
    let (kind, payload) = match job {
        Job::ErasePost(id) => ("ERASE_POST", serde_json::json!({ "id": id })),
        Job::DeleteObject { key, only_if_unused } => {
            ("DELETE_OBJECT", serde_json::json!({ "key": key, "onlyIfUnused": only_if_unused }))
        }
        Job::EraseAccount(id) => ("ERASE_ACCOUNT", serde_json::json!({ "id": id })),
    };
    let seconds = i64::try_from(delay.as_secs()).unwrap_or(i64::MAX);
    sqlx::query(
        "INSERT INTO jobs (kind, payload, run_after)
         VALUES ($1, $2::text::jsonb, now() + $3 * interval '1 second')",
    )
    .bind(kind)
    .bind(payload.to_string())
    .bind(seconds)
    .execute(db)
    .await?;
    Ok(())
}
