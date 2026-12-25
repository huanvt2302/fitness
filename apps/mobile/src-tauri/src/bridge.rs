//! What Android services may ask the core. Replies are JSON: `{"ok": …}` or `{"error": …}`.

use std::{
    future::Future,
    panic::{AssertUnwindSafe, catch_unwind},
    path::Path,
};

use fitness_contracts::{ErrorCode, IpcError};
use fitness_domain::{ValidationError, fitness::recorder::Sample};
use fitness_mobile_core::{Clock, CoreError, SystemClock, reminders, runs::RunCommand};
use jiff::tz::TimeZone;
use serde::Serialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::core::Core;

type Reply = Result<Value, CoreError>;

/// A panic must not cross into Java, where it would end the process and the run.
pub fn answer(work: impl Future<Output = Reply>) -> String {
    let result = catch_unwind(AssertUnwindSafe(|| tauri::async_runtime::block_on(work)));
    let error: IpcError = match result {
        Ok(Ok(value)) => return json!({ "ok": value }).to_string(),
        Ok(Err(error)) => error.into(),
        Err(_) => ErrorCode::Internal.into(),
    };
    json!({ "error": error }).to_string()
}

pub async fn append(dir: &Path, session: &str, samples: &str) -> Reply {
    let samples: Vec<Sample> = serde_json::from_str(samples).map_err(|_| invalid("samples"))?;
    to_value(Core::get(dir).await?.runs.append(id(session)?, &samples).await?)
}

pub async fn command(dir: &Path, session: &str, command: &str) -> Reply {
    let command = match command {
        "PAUSE" => RunCommand::Pause,
        "RESUME" => RunCommand::Resume,
        _ => return Err(invalid("command")),
    };
    to_value(Core::get(dir).await?.runs.command(id(session)?, command).await?)
}

pub async fn current(dir: &Path) -> Reply {
    Ok(json!({ "run": Core::get(dir).await?.runs.current().await }))
}

pub async fn rebuild_reminders(dir: &Path, zone: &str) -> Reply {
    let zone = TimeZone::get(zone).map_err(|_| invalid("zone"))?;
    let alarms =
        reminders::rebuild(&Core::get(dir).await?.storage, &zone, SystemClock.wall_ms(), None).await?;
    let alarms: Vec<_> =
        alarms.iter().map(|a| json!({ "alarmId": a.alarm_id, "fireAtMs": a.fire_at_ms })).collect();
    Ok(json!({ "alarms": alarms }))
}

fn id(text: &str) -> Result<Uuid, CoreError> {
    Uuid::parse_str(text).map_err(|_| invalid("sessionId"))
}

fn invalid(field: &'static str) -> CoreError {
    ValidationError { field, reason: "invalid" }.into()
}

fn to_value(value: impl Serialize) -> Reply {
    serde_json::to_value(value).map_err(|_| CoreError::Corrupt("reply"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn code(reply: &str) -> String {
        serde_json::from_str::<Value>(reply).unwrap()["error"]["code"].as_str().unwrap().to_owned()
    }

    #[test]
    fn a_panic_becomes_an_error_code() {
        assert_eq!(code(&answer(async { panic!("deliberate") })), "INTERNAL");
        // The next call still works.
        assert_eq!(answer(async { Ok(json!({ "n": 1 })) }), r#"{"ok":{"n":1}}"#);
    }

    #[test]
    fn unusable_input_is_refused_before_opening_storage() {
        let dir = Path::new("/nonexistent");
        assert_eq!(code(&answer(append(dir, "x", "not json"))), "VALIDATION");
        assert_eq!(code(&answer(command(dir, "x", "FINISH"))), "VALIDATION");
        assert_eq!(code(&answer(rebuild_reminders(dir, "Nowhere"))), "VALIDATION");
    }

    #[test]
    fn works_without_a_window() {
        let dir = tempfile::TempDir::new().unwrap();
        assert_eq!(answer(current(dir.path())), r#"{"ok":{"run":null}}"#);
        assert_eq!(answer(rebuild_reminders(dir.path(), "Asia/Ho_Chi_Minh")), r#"{"ok":{"alarms":[]}}"#);
        assert_eq!(code(&answer(append(dir.path(), &Uuid::nil().to_string(), "[]"))), "NOT_FOUND");
    }
}
