use async_trait::async_trait;
use fitness_domain::health::ExternalExercise;
use fitness_mobile_core::health::{Changes, HealthError, HealthSource, RangePage};
use serde::Deserialize;
use tauri::Runtime;
use tauri_plugin_android_platform::{AndroidPlatform, PlatformError};

/// Reads Health Connect for the import rules in `mobile-core`.
pub struct HealthConnect<'a, R: Runtime>(pub &'a AndroidPlatform<R>);

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RangeReply {
    records: Vec<ExternalExercise>,
    next_page: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct ChangesReply {
    expired: bool,
    upserted: Vec<ExternalExercise>,
    deleted: Vec<String>,
    next_token: String,
    has_more: bool,
}

pub fn health_error(error: PlatformError) -> HealthError {
    match error {
        PlatformError::PermissionDenied => HealthError::PermissionDenied,
        PlatformError::Unavailable => HealthError::Unavailable,
        PlatformError::Failed(name) => {
            eprintln!("Health Connect failed: {name}");
            HealthError::Failed
        }
    }
}

#[async_trait]
impl<R: Runtime> HealthSource for HealthConnect<'_, R> {
    async fn new_token(&self) -> Result<String, HealthError> {
        self.0.health_new_token().await.map_err(health_error)
    }

    async fn range(&self, from_ms: i64, to_ms: i64, page: Option<String>) -> Result<RangePage, HealthError> {
        let reply: RangeReply = self.0.health_range(from_ms, to_ms, page).await.map_err(health_error)?;
        Ok(RangePage { records: reply.records, next_page: reply.next_page })
    }

    async fn changes(&self, token: &str) -> Result<Changes, HealthError> {
        let reply: ChangesReply = self.0.health_changes(token).await.map_err(health_error)?;
        Ok(if reply.expired {
            Changes::Expired
        } else {
            Changes::Page {
                upserted: reply.upserted,
                deleted: reply.deleted,
                next_token: reply.next_token,
                has_more: reply.has_more,
            }
        })
    }
}
