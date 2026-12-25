//! Phase 0 experiment for reminders. Removed with task T051.

use fitness_contracts::{ErrorCode, IpcError};
use fitness_domain::schedule::Schedule;
use fitness_mobile_core::{Clock, SystemClock, reminders};
use jiff::{SignedDuration, Timestamp, civil::time, tz::TimeZone};
use tauri::{AppHandle, State};
use tauri_plugin_android_platform::{AlarmEntry, AndroidPlatformExt};
use uuid::Uuid;

use crate::{commands::failed, core::Core, health_commands::platform_failed};

/// Plans `count` daily workouts, one each minute from `first_minutes` from now.
#[tauri::command]
pub async fn spike_reminders(
    app: AppHandle,
    core: State<'_, &'static Core>,
    zone: String,
    count: u32,
    first_minutes: u32,
) -> Result<usize, IpcError> {
    let internal = || IpcError::from(ErrorCode::Internal);
    let zone = TimeZone::get(&zone).map_err(|_| internal())?;
    app.android_platform().notification_permission().await.map_err(platform_failed)?;
    let now = SystemClock.wall_ms();
    for n in 0..count.min(20) {
        let start = Timestamp::from_millisecond(now).map_err(|_| internal())?;
        let at = zone.to_datetime(start + SignedDuration::from_mins(i64::from(first_minutes + n)));
        let schedule = Schedule {
            start_date: at.date(),
            end_date: Some(at.date()),
            local_time: time(at.hour(), at.minute(), 0, 0),
            weekday_mask: 127,
            is_rest_day: false,
            reminder_minutes_before: Some(0),
            exceptions: vec![],
        };
        // A new ID, because a cancelled plan stays cancelled.
        reminders::save_schedule(&core.storage, Uuid::now_v7(), "Test", &schedule, now)
            .await
            .map_err(failed)?;
    }
    let alarms: Vec<_> = reminders::rebuild(&core.storage, &zone, now, None)
        .await
        .map_err(failed)?
        .into_iter()
        .map(|a| AlarmEntry { alarm_id: a.alarm_id, fire_at_ms: a.fire_at_ms })
        .collect();
    app.android_platform().alarms_replace(&alarms).await.map_err(platform_failed)?;
    Ok(alarms.len())
}
