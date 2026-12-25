//! What Android services may ask the core. Replies are JSON: `{"ok": …}` or `{"error": …}`.

use std::{
    future::Future,
    panic::{AssertUnwindSafe, catch_unwind},
    sync::Arc,
};

use fitness_contracts::{ErrorCode, IpcError};
use fitness_domain::{ValidationError, fitness::recorder::Sample};
use fitness_mobile_core::{Account, Clock, CoreError, MobileCore, SystemClock, reminders, runs::RunCommand};
use jiff::tz::TimeZone;
use serde::Serialize;
use serde_json::{Value, json};
use uuid::Uuid;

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

pub async fn append(core: &MobileCore, session: &str, samples: &str) -> Reply {
    let samples: Vec<Sample> = serde_json::from_str(samples).map_err(|_| invalid("samples"))?;
    to_value(open_account(core)?.runs.append(id(session)?, &samples).await?)
}

pub async fn command(core: &MobileCore, session: &str, command: &str) -> Reply {
    let command = match command {
        "PAUSE" => RunCommand::Pause,
        "RESUME" => RunCommand::Resume,
        _ => return Err(invalid("command")),
    };
    to_value(open_account(core)?.runs.command(id(session)?, command).await?)
}

pub async fn current(core: &MobileCore) -> Reply {
    let run = match core.account() {
        Some(account) => account.runs.current().await,
        None => None,
    };
    Ok(json!({ "run": run }))
}

pub async fn rebuild_reminders(core: &MobileCore, zone: &str) -> Reply {
    let zone = TimeZone::get(zone).map_err(|_| invalid("zone"))?;
    let alarms = match core.account() {
        Some(account) => reminders::rebuild(&account.storage, &zone, SystemClock.wall_ms(), None).await?,
        // Android then cancels what is left of an earlier account.
        None => Vec::new(),
    };
    let alarms: Vec<_> =
        alarms.iter().map(|a| json!({ "alarmId": a.alarm_id, "fireAtMs": a.fire_at_ms })).collect();
    Ok(json!({ "alarms": alarms }))
}

/// The recording service ends itself after "not found".
fn open_account(core: &MobileCore) -> Result<Arc<Account>, CoreError> {
    core.account().ok_or(CoreError::NotFound)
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
    use fitness_domain::schedule::Schedule;
    use jiff::civil::{date, time};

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

    /// Opens the core as an Android service does: without a window, and maybe with an account.
    fn core(dir: &std::path::Path, account: Option<Uuid>) -> MobileCore {
        if let Some(id) = account {
            std::fs::write(dir.join("active-account"), id.to_string()).unwrap();
        }
        let settings = fitness_mobile_core::BuildSettings::default();
        tauri::async_runtime::block_on(MobileCore::open(dir, Arc::new(SystemClock), settings)).unwrap()
    }

    fn daily() -> Schedule {
        Schedule {
            start_date: date(2026, 1, 1),
            end_date: None,
            local_time: time(18, 0, 0, 0),
            weekday_mask: 127,
            is_rest_day: false,
            reminder_minutes_before: Some(0),
            exceptions: vec![],
        }
    }

    #[test]
    fn unusable_input_is_refused() {
        let dir = tempfile::TempDir::new().unwrap();
        let core = core(dir.path(), Some(Uuid::from_u128(7)));
        assert_eq!(code(&answer(append(&core, "x", "not json"))), "VALIDATION");
        assert_eq!(code(&answer(append(&core, "x", "[]"))), "VALIDATION");
        assert_eq!(code(&answer(command(&core, "x", "FINISH"))), "VALIDATION");
        assert_eq!(code(&answer(rebuild_reminders(&core, "Nowhere"))), "VALIDATION");
    }

    #[test]
    fn without_an_account_there_is_nothing_to_do() {
        let dir = tempfile::TempDir::new().unwrap();
        let core = core(dir.path(), None);
        let id = Uuid::nil().to_string();
        assert_eq!(answer(current(&core)), r#"{"ok":{"run":null}}"#);
        assert_eq!(answer(rebuild_reminders(&core, "Asia/Ho_Chi_Minh")), r#"{"ok":{"alarms":[]}}"#);
        assert_eq!(code(&answer(append(&core, &id, "[]"))), "NOT_FOUND");
        assert_eq!(code(&answer(command(&core, &id, "PAUSE"))), "NOT_FOUND");
    }

    #[test]
    fn works_for_the_open_account_without_a_window() {
        let dir = tempfile::TempDir::new().unwrap();
        let core = core(dir.path(), Some(Uuid::from_u128(7)));
        let account = core.account().unwrap();
        assert_eq!(answer(current(&core)), r#"{"ok":{"run":null}}"#);

        let run = tauri::async_runtime::block_on(account.runs.start(420)).unwrap();
        let id = run.session_id.to_string();
        let read = |reply: String| serde_json::from_str::<Value>(&reply).unwrap();
        assert_eq!(read(answer(current(&core)))["ok"]["run"]["sessionId"], id);
        assert_eq!(read(answer(append(&core, &id, "[]")))["ok"]["state"], "RECORDING");
        assert_eq!(read(answer(command(&core, &id, "PAUSE")))["ok"]["state"], "PAUSED");

        let (plan, now) = (daily(), SystemClock.wall_ms());
        let saved = reminders::save_schedule(&account.storage, Uuid::from_u128(1), "Test", &plan, now);
        tauri::async_runtime::block_on(saved).unwrap();
        let alarms = read(answer(rebuild_reminders(&core, "Asia/Ho_Chi_Minh")));
        assert!(alarms["ok"]["alarms"].as_array().unwrap().len() >= 14, "{alarms}");
    }
}
