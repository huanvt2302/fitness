use async_trait::async_trait;
use fitness_domain::health::{ExternalExercise, HealthType};
use fitness_mobile_core::health::{Changes, Granted, HealthError, HealthSource, RangePage, StepDays};
use serde::Deserialize;
use tauri::Runtime;
use tauri_plugin_android_platform::{AndroidPlatform, PlatformError};

/// Reads Health Connect for the import rules in `mobile-core`.
pub struct HealthConnect<'a, R: Runtime>(pub &'a AndroidPlatform<R>);

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RangeReply {
    granted: Granted,
    records: Vec<ExternalExercise>,
    next_page: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct ChangesReply {
    expired: bool,
    granted: Granted,
    upserted: Vec<ExternalExercise>,
    deleted: Vec<String>,
    next_token: String,
    has_more: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct StepsReply {
    granted: Granted,
    from_date: String,
    to_date: String,
    days: Vec<StepsDay>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct StepsDay {
    local_date: String,
    steps: u32,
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

impl<R: Runtime> HealthConnect<'_, R> {
    /// Android also refuses when the app is no longer open. Only a missing permission is reported as one.
    async fn reading<T>(
        &self,
        answer: Result<T, PlatformError>,
        needed: HealthType,
    ) -> Result<T, HealthError> {
        match answer.map_err(health_error) {
            Err(HealthError::PermissionDenied) if self.granted().await?.contains(&needed) => {
                Err(HealthError::Failed)
            }
            answer => answer,
        }
    }
}

#[async_trait]
impl<R: Runtime> HealthSource for HealthConnect<'_, R> {
    async fn granted(&self) -> Result<Granted, HealthError> {
        let state = self.0.health_state().await.map_err(health_error)?;
        if state.availability != "AVAILABLE" {
            return Err(HealthError::Unavailable);
        }
        serde_json::from_value(state.granted.into()).map_err(|_| HealthError::Failed)
    }

    async fn new_token(&self) -> Result<String, HealthError> {
        self.reading(self.0.health_new_token().await, HealthType::Exercise).await
    }

    async fn range(&self, from_ms: i64, to_ms: i64, page: Option<String>) -> Result<RangePage, HealthError> {
        let answer = self.0.health_range(from_ms, to_ms, page).await;
        let reply: RangeReply = self.reading(answer, HealthType::Exercise).await?;
        Ok(RangePage { granted: reply.granted, records: reply.records, next_page: reply.next_page })
    }

    async fn changes(&self, token: &str) -> Result<Changes, HealthError> {
        let answer = self.0.health_changes(token).await;
        let reply: ChangesReply = self.reading(answer, HealthType::Exercise).await?;
        Ok(if reply.expired {
            Changes::Expired
        } else {
            Changes::Page {
                granted: reply.granted,
                upserted: reply.upserted,
                deleted: reply.deleted,
                next_token: reply.next_token,
                has_more: reply.has_more,
            }
        })
    }

    async fn steps(&self, days: u32) -> Result<StepDays, HealthError> {
        let reply: StepsReply = self.reading(self.0.health_steps(days).await, HealthType::Steps).await?;
        let StepsReply { granted, from_date, to_date, days } = reply;
        let days = days.into_iter().map(|day| (day.local_date, day.steps)).collect();
        Ok(StepDays { granted, from_date, to_date, days })
    }
}
