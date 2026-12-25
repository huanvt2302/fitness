use std::sync::Arc;

use fitness_contracts::{
    ActiveRun, ErrorCode, FieldError, IpcError, Page, PageRequest, PhoneMaker, RunCheck, RunDetail,
    RunProblem, RunRequest, RunRoute, RunRouteRequest, RunStartRequest, RunSummary, RunWarning,
};
use fitness_domain::fitness::readiness::{self, Maker, PhoneFacts, Problem, Warning};
use fitness_mobile_core::{
    Account, Clock, CoreError, MobileCore, SystemClock, running,
    runs::{RunCommand, RunService},
};
use tauri::{AppHandle, State, ipc::Channel};
use tauri_plugin_android_platform::{AndroidPlatformExt, PermissionResult, PlatformError};
use tokio::time::{Duration, MissedTickBehavior, interval};

use crate::{
    android,
    commands::{Reply, failed},
    health_commands::platform_failed,
    watch::Watchers,
};

/// How often an open page looks whether the run is still being recorded.
const ALIVE_CHECK: Duration = Duration::from_secs(15);
/// A service that brings nothing after so many starts in a row will not record.
const MAX_RESTARTS: u32 = 2;

#[tauri::command]
pub async fn run_check(app: AppHandle) -> Reply<RunCheck> {
    let ready = readiness::check(&facts(&app).await?);
    Ok(RunCheck {
        problem: ready.problem.map(|problem| match problem {
            Problem::NoGps => RunProblem::NoGps,
            Problem::LocationOff => RunProblem::LocationOff,
        }),
        asks_permission: ready.asks_permission,
        warnings: ready
            .warnings
            .into_iter()
            .map(|warning| match warning {
                Warning::ScreenOffStopsGps => RunWarning::ScreenOffStopsGps,
                Warning::BackgroundRestricted => RunWarning::BackgroundRestricted,
                Warning::NotificationsOff => RunWarning::NotificationsOff,
            })
            .collect(),
        maker: match ready.maker {
            Maker::Samsung => PhoneMaker::Samsung,
            Maker::Xiaomi => PhoneMaker::Xiaomi,
            Maker::Oppo => PhoneMaker::Oppo,
            Maker::Vivo => PhoneMaker::Vivo,
            Maker::Huawei => PhoneMaker::Huawei,
            Maker::Other => PhoneMaker::Other,
        },
    })
}

#[tauri::command]
pub async fn run_current(core: State<'_, MobileCore>) -> Reply<Option<ActiveRun>> {
    match core.account() {
        Some(account) => Ok(account.runs.current().await),
        None => Ok(None),
    }
}

#[tauri::command]
pub async fn run_start(
    app: AppHandle,
    core: State<'_, MobileCore>,
    request: RunStartRequest,
) -> Reply<ActiveRun> {
    let account = core.signed_in().await.map_err(failed)?;
    account.runs.check_free().await.map_err(failed)?;
    prepare(&app).await?;
    let now = android::now(&app).await;
    let plan = request.occurrence.map(|occurrence| (&now, occurrence));
    let run = account.runs.start(request.utc_offset_minutes, plan).await.map_err(failed)?;
    if let Err(error) = app.android_platform().recording_start(&run.session_id.to_string()).await {
        // Without the service nothing would be recorded, so no empty run is left behind.
        account.runs.command(run.session_id, RunCommand::Discard).await.map_err(failed)?;
        return Err(platform_failed(error));
    }
    android::set_reminders(&app, &account).await;
    Ok(run)
}

#[tauri::command]
pub async fn run_pause(app: AppHandle, core: State<'_, MobileCore>, request: RunRequest) -> Reply<ActiveRun> {
    change(&app, open_account(&core)?, request, RunCommand::Pause).await
}

#[tauri::command]
pub async fn run_resume(
    app: AppHandle,
    core: State<'_, MobileCore>,
    request: RunRequest,
) -> Reply<ActiveRun> {
    let account = open_account(&core)?;
    // The permission or the location may have been switched off since the start.
    prepare(&app).await?;
    let run = account.runs.command(request.session_id, RunCommand::Resume).await.map_err(failed)?;
    // The service may have ended, or never have started.
    let started = app.android_platform().recording_start(&run.session_id.to_string()).await;
    keep_recording(&account.runs, run, started).await
}

#[tauri::command]
pub async fn run_finish(
    app: AppHandle,
    core: State<'_, MobileCore>,
    request: RunRequest,
) -> Reply<ActiveRun> {
    let account = open_account(&core)?;
    let run = change(&app, account.clone(), request, RunCommand::Finish).await?;
    android::set_reminders(&app, &account).await;
    Ok(run)
}

#[tauri::command]
pub async fn run_discard(
    app: AppHandle,
    core: State<'_, MobileCore>,
    request: RunRequest,
) -> Reply<ActiveRun> {
    let account = open_account(&core)?;
    let run = change(&app, account.clone(), request, RunCommand::Discard).await?;
    android::set_reminders(&app, &account).await;
    Ok(run)
}

#[tauri::command]
pub async fn run_list(core: State<'_, MobileCore>, request: PageRequest) -> Reply<Page<RunSummary>> {
    let account = core.signed_in().await.map_err(failed)?;
    running::list(&account.storage, request.cursor.as_deref()).await.map_err(failed)
}

#[tauri::command]
pub async fn run_get(core: State<'_, MobileCore>, request: RunRequest) -> Reply<RunDetail> {
    let account = core.signed_in().await.map_err(failed)?;
    running::get(&account.storage, request.session_id).await.map_err(failed)
}

#[tauri::command]
pub async fn run_route(core: State<'_, MobileCore>, request: RunRouteRequest) -> Reply<RunRoute> {
    let account = core.signed_in().await.map_err(failed)?;
    running::route(&account.storage, request.session_id, request.whole).await.map_err(failed)
}

#[tauri::command]
pub async fn run_delete_route(core: State<'_, MobileCore>, request: RunRequest) -> Reply<RunDetail> {
    let account = core.signed_in().await.map_err(failed)?;
    running::delete_route(&account.storage, request.session_id, SystemClock.wall_ms()).await.map_err(failed)
}

/// Without the service nothing would be recorded. The run is then paused, so that "Resume" can try again.
async fn keep_recording(
    runs: &RunService,
    run: ActiveRun,
    started: Result<(), PlatformError>,
) -> Reply<ActiveRun> {
    if let Err(error) = started {
        runs.command(run.session_id, RunCommand::Pause).await.map_err(failed)?;
        return Err(platform_failed(error));
    }
    Ok(run)
}

/// Sends the current state, then each change, until the page is replaced. Rests while the page is not visible.
/// Android can end the service without a word. While the page is visible, the service may be started again.
#[tauri::command]
pub fn run_watch(
    app: AppHandle,
    core: State<'_, MobileCore>,
    watchers: State<'_, Watchers>,
    channel: Channel<Option<ActiveRun>>,
) {
    // Holds the account no longer than needed: it may be closed while the page still watches.
    let progress = core.account().map(|account| account.runs.subscribe());
    let core = core.inner().clone();
    let mut visible = watchers.visible.subscribe();
    watchers.run.replace(async move {
        let Some(mut progress) = progress else {
            let _ = channel.send(None);
            return;
        };
        let mut check = interval(ALIVE_CHECK);
        check.set_missed_tick_behavior(MissedTickBehavior::Delay);
        let mut restarts = 0;
        progress.mark_changed();
        loop {
            if visible.wait_for(|visible| *visible).await.is_err() {
                return;
            }
            tokio::select! {
                changed = progress.changed() => {
                    let run = progress.borrow_and_update().clone();
                    if changed.is_err() || channel.send(run).is_err() {
                        return;
                    }
                }
                changed = visible.changed() => {
                    if changed.is_err() {
                        return;
                    }
                    check.reset_immediately();
                }
                _ = check.tick() => {
                    if let Some(account) = core.account() {
                        let start = async |id: String| app.android_platform().recording_start(&id).await;
                        keep_alive(&account.runs, &mut restarts, start).await;
                    }
                }
            }
        }
    });
}

/// Starts the service again when nothing was saved for a while. When that does not help, the run is paused.
async fn keep_alive(
    runs: &RunService,
    restarts: &mut u32,
    start: impl AsyncFnOnce(String) -> Result<(), PlatformError>,
) {
    let run = if runs.needs_service().await { runs.current().await } else { None };
    let Some(run) = run else {
        *restarts = 0;
        return;
    };
    *restarts += 1;
    if *restarts <= MAX_RESTARTS && start(run.session_id.to_string()).await.is_ok() {
        return;
    }
    *restarts = 0;
    if let Err(error) = runs.command(run.session_id, RunCommand::Pause).await {
        eprintln!("the run could not be paused: {error}");
    }
}

async fn facts(app: &AppHandle) -> Reply<PhoneFacts> {
    app.android_platform().recording_check().await.map_err(platform_failed)
}

fn refused(code: ErrorCode, field: &str, reason: &str) -> IpcError {
    IpcError { fields: vec![FieldError { field: field.into(), reason: reason.into() }], ..code.into() }
}

/// Everything that a recording needs, in the order in which the person can change it.
async fn prepare(app: &AppHandle) -> Reply<()> {
    let platform = app.android_platform();
    let facts = facts(app).await?;
    if !facts.has_gps {
        return Err(refused(ErrorCode::CapabilityUnavailable, "gps", "missing"));
    }
    allowed(platform.location_permission().await.map_err(platform_failed)?)?;
    if !facts.location_on {
        return Err(refused(ErrorCode::Conflict, "location", "off"));
    }
    // Recording works without the notification being visible, so a refusal is accepted.
    platform.notification_permission().await.map_err(platform_failed)?;
    Ok(())
}

fn allowed(answer: PermissionResult) -> Reply<()> {
    let reason = match answer {
        PermissionResult::Granted => return Ok(()),
        PermissionResult::Denied => "denied",
        PermissionResult::Blocked => "blocked",
        PermissionResult::Approximate => "approximate",
    };
    Err(refused(ErrorCode::PermissionDenied, "location", reason))
}

/// A run can still be open after the session of its owner ended.
fn open_account(core: &MobileCore) -> Reply<Arc<Account>> {
    core.account().ok_or_else(|| failed(CoreError::NotFound))
}

async fn change(
    app: &AppHandle,
    account: Arc<Account>,
    request: RunRequest,
    command: RunCommand,
) -> Reply<ActiveRun> {
    let run = account.runs.command(request.session_id, command).await.map_err(failed)?;
    app.android_platform().recording_refresh().await.map_err(platform_failed)?;
    Ok(run)
}

#[cfg(test)]
mod tests {
    use fitness_contracts::RunState;
    use fitness_mobile_core::BuildSettings;

    use super::*;

    #[tokio::test]
    async fn a_run_that_nothing_records_is_paused_and_can_be_resumed() {
        let dir = tempfile::TempDir::new().unwrap();
        let core = crate::phone::core(dir.path(), true, BuildSettings::default()).await;
        let account = core.account().unwrap();
        let run = account.runs.start(420, None).await.unwrap();

        let refused = keep_recording(&account.runs, run.clone(), Err(PlatformError::PermissionDenied)).await;
        assert_eq!(refused.unwrap_err().code, ErrorCode::PermissionDenied);
        assert_eq!(account.runs.current().await.unwrap().state, RunState::Paused);

        let run = account.runs.command(run.session_id, RunCommand::Resume).await.unwrap();
        assert_eq!(keep_recording(&account.runs, run, Ok(())).await.unwrap().state, RunState::Recording);
        assert_eq!(account.runs.current().await.unwrap().state, RunState::Recording);
    }

    /// A phone whose time the test moves.
    struct Hands(std::sync::atomic::AtomicU64);

    impl Clock for Hands {
        fn mono_ms(&self) -> u64 {
            self.0.load(std::sync::atomic::Ordering::SeqCst)
        }
        fn wall_ms(&self) -> i64 {
            1_800_000_000_000 + i64::try_from(self.mono_ms()).unwrap()
        }
    }

    #[tokio::test]
    async fn a_service_that_brings_nothing_is_started_twice_and_then_the_run_is_paused() {
        let dir = tempfile::TempDir::new().unwrap();
        std::fs::write(dir.path().join("active-account"), uuid::Uuid::from_u128(7).to_string()).unwrap();
        let hands = Arc::new(Hands(1_000.into()));
        let core = MobileCore::open(dir.path(), hands.clone(), BuildSettings::default()).await.unwrap();
        let runs = &core.account().unwrap().runs;
        let id = runs.start(420, None).await.unwrap().session_id;
        let state = async || runs.current().await.unwrap().state;
        let (mut restarts, starts) = (0, std::cell::Cell::new(0));
        let start = async |_: String| {
            starts.set(starts.get() + 1);
            Ok(())
        };
        keep_alive(runs, &mut restarts, start).await;
        assert_eq!(starts.get(), 0);

        // The service is gone, and the first start brings it back.
        hands.0.fetch_add(61_000, std::sync::atomic::Ordering::SeqCst);
        keep_alive(runs, &mut restarts, start).await;
        runs.append(id, &[]).await.unwrap();
        keep_alive(runs, &mut restarts, start).await;
        assert_eq!((starts.get(), restarts), (1, 0));

        hands.0.fetch_add(61_000, std::sync::atomic::Ordering::SeqCst);
        for _ in 0..2 {
            keep_alive(runs, &mut restarts, start).await;
            assert_eq!(state().await, RunState::Recording);
        }
        keep_alive(runs, &mut restarts, start).await;
        assert_eq!((starts.get(), state().await), (3, RunState::Paused));

        // Android refuses the start.
        runs.command(id, RunCommand::Resume).await.unwrap();
        hands.0.fetch_add(61_000, std::sync::atomic::Ordering::SeqCst);
        keep_alive(runs, &mut restarts, async |_| Err(PlatformError::PermissionDenied)).await;
        assert_eq!(state().await, RunState::Paused);
    }

    #[test]
    fn every_refusal_of_the_location_has_its_own_reason() {
        assert!(allowed(PermissionResult::Granted).is_ok());
        for (answer, reason) in [
            (PermissionResult::Denied, "denied"),
            (PermissionResult::Blocked, "blocked"),
            (PermissionResult::Approximate, "approximate"),
        ] {
            let error = allowed(answer).unwrap_err();
            assert_eq!((error.code, error.fields[0].reason.as_str()), (ErrorCode::PermissionDenied, reason));
        }
    }
}
