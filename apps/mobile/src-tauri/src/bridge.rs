//! What Android services may ask the core. Replies are JSON: `{"ok": …}` or `{"error": …}`.

use std::{
    future::Future,
    panic::{AssertUnwindSafe, catch_unwind},
    sync::Arc,
};

use fitness_contracts::{ErrorCode, IpcError};
use fitness_domain::{ValidationError, fitness::recorder::Sample};
use fitness_mobile_core::{
    Account, CoreError, MobileCore, Now, SystemClock,
    reminders::{self, Alarms, ReminderAnswer},
    runs::RunCommand,
    widget,
};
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
    let samples: Vec<Sample> = serde_json::from_str(samples).map_err(|_| invalid())?;
    to_value(open_account(core)?.runs.append(id(session)?, &samples).await?)
}

pub async fn command(core: &MobileCore, session: &str, command: &str) -> Reply {
    let command = match command {
        "PAUSE" => RunCommand::Pause,
        "RESUME" => RunCommand::Resume,
        "FINISH" => RunCommand::Finish,
        _ => return Err(invalid()),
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
    let now = now(zone)?;
    Ok(list(match core.account() {
        Some(account) => reminders::rebuild(&account.storage, &now).await?,
        // Android then cancels what is left of an earlier account.
        None => Alarms::default(),
    }))
}

/// What a due reminder says. Null: show nothing.
pub async fn show_reminder(core: &MobileCore, zone: &str, alarm: &str) -> Reply {
    let (now, alarm) = (now(zone)?, alarm_id(alarm)?);
    let shown = match core.account() {
        Some(account) => reminders::show(&account.storage, &now, alarm).await?,
        None => None,
    };
    let shown = shown.map(|shown| json!({ "title": shown.title, "localTime": shown.local_time }));
    Ok(json!({ "reminder": shown }))
}

pub async fn answer_reminder(core: &MobileCore, zone: &str, alarm: &str, answer: &str) -> Reply {
    let (now, alarm) = (now(zone)?, alarm_id(alarm)?);
    let answer = match answer {
        "SNOOZE" => ReminderAnswer::Snooze,
        "SKIP" => ReminderAnswer::Skip,
        "DONE" => ReminderAnswer::Done,
        _ => return Err(invalid()),
    };
    let alarms = reminders::answer(&open_account(core)?.storage, &now, alarm, answer).await?;
    core.plan_changed();
    Ok(list(alarms))
}

/// Null: nobody is signed in, or nothing was turned on.
pub async fn read_widget(core: &MobileCore, zone: &str) -> Reply {
    let now = now(zone)?;
    let shown = match core.account() {
        Some(account) => widget::view(&account.storage, &now).await?,
        None => None,
    };
    Ok(json!({ "widget": shown }))
}

fn list(Alarms { alarms, refresh_daily }: Alarms) -> Value {
    let alarms: Vec<_> =
        alarms.iter().map(|a| json!({ "alarmId": a.alarm_id, "fireAtMs": a.fire_at_ms })).collect();
    json!({ "alarms": alarms, "refreshDaily": refresh_daily })
}

/// Reminders need no boot counter.
fn now(zone: &str) -> Result<Now, CoreError> {
    let zone = TimeZone::get(zone).map_err(|_| invalid())?;
    Ok(Now::read(&SystemClock, -1, zone))
}

fn alarm_id(text: &str) -> Result<i64, CoreError> {
    text.parse().map_err(|_| invalid())
}

/// The recording service ends itself after "not found".
fn open_account(core: &MobileCore) -> Result<Arc<Account>, CoreError> {
    core.account().ok_or(CoreError::NotFound)
}

fn id(text: &str) -> Result<Uuid, CoreError> {
    Uuid::parse_str(text).map_err(|_| invalid())
}

fn invalid() -> CoreError {
    ValidationError { field: "request", reason: "invalid" }.into()
}

fn to_value(value: impl Serialize) -> Reply {
    serde_json::to_value(value).map_err(|_| CoreError::Corrupt("reply"))
}

#[cfg(test)]
mod tests {
    use fitness_mobile_core::plans::schedule_save;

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

    #[test]
    fn unusable_input_is_refused() {
        let dir = tempfile::TempDir::new().unwrap();
        let core = core(dir.path(), Some(Uuid::from_u128(7)));
        assert_eq!(code(&answer(append(&core, "x", "not json"))), "VALIDATION");
        assert_eq!(code(&answer(append(&core, "x", "[]"))), "VALIDATION");
        assert_eq!(code(&answer(command(&core, "x", "DISCARD"))), "VALIDATION");
        assert_eq!(code(&answer(rebuild_reminders(&core, "Nowhere"))), "VALIDATION");
        assert_eq!(code(&answer(show_reminder(&core, "UTC", "x"))), "VALIDATION");
        assert_eq!(code(&answer(answer_reminder(&core, "UTC", "1", "OPEN"))), "VALIDATION");
    }

    #[test]
    fn without_an_account_there_is_nothing_to_do() {
        let dir = tempfile::TempDir::new().unwrap();
        let core = core(dir.path(), None);
        let id = Uuid::nil().to_string();
        assert_eq!(answer(current(&core)), r#"{"ok":{"run":null}}"#);
        assert_eq!(
            answer(rebuild_reminders(&core, "Asia/Ho_Chi_Minh")),
            r#"{"ok":{"alarms":[],"refreshDaily":false}}"#
        );
        assert_eq!(answer(show_reminder(&core, "UTC", "1")), r#"{"ok":{"reminder":null}}"#);
        assert_eq!(answer(read_widget(&core, "UTC")), r#"{"ok":{"widget":null}}"#);
        assert_eq!(code(&answer(answer_reminder(&core, "UTC", "1", "DONE"))), "NOT_FOUND");
        assert_eq!(code(&answer(append(&core, &id, "[]"))), "NOT_FOUND");
        assert_eq!(code(&answer(command(&core, &id, "PAUSE"))), "NOT_FOUND");
    }

    #[test]
    fn works_for_the_open_account_without_a_window() {
        let dir = tempfile::TempDir::new().unwrap();
        let core = core(dir.path(), Some(Uuid::from_u128(7)));
        let account = core.account().unwrap();
        assert_eq!(answer(current(&core)), r#"{"ok":{"run":null}}"#);

        let run = tauri::async_runtime::block_on(account.runs.start(420, None)).unwrap();
        let id = run.session_id.to_string();
        let read = |reply: String| serde_json::from_str::<Value>(&reply).unwrap();
        assert_eq!(read(answer(current(&core)))["ok"]["run"]["sessionId"], id);
        assert_eq!(read(answer(append(&core, &id, "[]")))["ok"]["state"], "RECORDING");
        assert_eq!(read(answer(command(&core, &id, "PAUSE")))["ok"]["state"], "PAUSED");
        assert_eq!(read(answer(command(&core, &id, "FINISH")))["ok"]["state"], "COMPLETED");
        assert_eq!(code(&answer(command(&core, &id, "FINISH"))), "NOT_FOUND");

        let now = now("Asia/Ho_Chi_Minh").unwrap();
        let today = now.zone.to_datetime(jiff::Timestamp::now()).date();
        let plan = json!({ "id": null, "title": "Test", "activityType": "GYM", "routineId": null,
            "isRestDay": false, "startDate": today.to_string(), "endDate": null, "localTime": "23:59",
            "weekdays": [1, 2, 3, 4, 5, 6, 7], "plannedMinutes": null, "reminderMinutesBefore": 0 });
        let plan = serde_json::from_value(plan).unwrap();
        tauri::async_runtime::block_on(schedule_save(&account.storage, &now, plan)).unwrap();
        let list = read(answer(rebuild_reminders(&core, "Asia/Ho_Chi_Minh")));
        let alarms = list["ok"]["alarms"].as_array().unwrap();
        assert!(alarms.len() >= 13 && list["ok"]["refreshDaily"] == true, "{list}");

        let shown = read(answer(read_widget(&core, "UTC")));
        let companion =
            json!({ "species": "FOX", "stage": 1, "level": 1, "streak": 0, "color": 0, "daysLeft": 1 });
        assert_eq!(shown["ok"]["widget"], json!({ "companion": companion, "week": null, "plan": null }));
        let choice = json!({ "showCompanion": false, "showWeek": true, "showPlan": true });
        let choice = serde_json::from_value(choice).unwrap();
        tauri::async_runtime::block_on(widget::update(&account.storage, &choice)).unwrap();
        let shown = read(answer(read_widget(&core, "Asia/Ho_Chi_Minh")));
        assert_eq!(shown["ok"]["widget"]["week"], json!({ "workouts": 1, "minutes": 0, "goal": null }));
        let next = &shown["ok"]["widget"]["plan"]["next"];
        assert_eq!((&next["title"], &next["localTime"]), (&json!("Test"), &json!("23:59")));

        let first = alarms[0]["alarmId"].to_string();
        let shown = read(answer(show_reminder(&core, "Asia/Ho_Chi_Minh", &first)));
        assert_eq!(shown["ok"]["reminder"], json!({ "title": "Test", "localTime": "23:59" }));
        let before = core.changes().borrow().plan;
        let after = read(answer(answer_reminder(&core, "Asia/Ho_Chi_Minh", &first, "SKIP")));
        assert_eq!(after["ok"]["alarms"].as_array().unwrap().len(), alarms.len() - 1);
        assert_eq!(core.changes().borrow().plan, before + 1);
    }
}
