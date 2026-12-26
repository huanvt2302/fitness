//! Commands for personal fitness: activities, timers, gym, plan, reminders, progress and goals.

use fitness_contracts::*;
use fitness_mobile_core::{
    MobileCore, activities, coach, companion, goals, gym, personal, plans, progress, ready, reminders,
    training,
    workouts::{self, session_current as open_session},
};
use tauri::{AppHandle, State};
use tauri_plugin_android_platform::{AndroidPlatformExt, PlatformError};

use crate::{
    android,
    commands::{Reply, failed},
    data_commands,
    health_commands::platform_failed,
};

/// `command => function of the core`. After `reminders`, Android gets a new list of alarms.
macro_rules! forward {
    ($($command:ident => $module:ident($($request:ident: $kind:ty)?) -> $answer:ty $(, then $after:ident)*;)+) => { $(
        #[tauri::command]
        pub async fn $command(
            app: AppHandle,
            core: State<'_, MobileCore>,
            $($request: $kind)?
        ) -> Reply<$answer> {
            let account = core.signed_in().await.map_err(failed)?;
            let now = android::now(&app).await;
            let answer = $module::$command(&account.storage, &now, $($request)?).await.map_err(failed)?;
            $(android::$after(&app, &account).await;)*
            Ok(answer)
        }
    )+ };
}

forward! {
    activity_create => activities(request: CreateActivityRequest) -> ActivityDto, then set_reminders;
    activity_get => activities(request: ActivityRequest) -> ActivityDetail;
    activity_update => activities(request: UpdateActivityRequest) -> ActivityDetail, then refresh_widget;
    activity_delete => activities(request: ActivityRequest) -> (), then set_reminders;

    timer_start => workouts(request: TimerStartRequest) -> ActiveSession, then set_reminders;
    session_resume => workouts(request: SessionRequest) -> ActiveSession;
    session_finish => workouts(request: SessionFinishRequest) -> ActivityDetail, then hide_rest, then set_reminders;
    session_discard => workouts(request: SessionRequest) -> (), then hide_rest, then set_reminders;

    exercise_list => gym() -> Vec<Exercise>;
    exercise_save => gym(request: ExerciseSaveRequest) -> Exercise;
    exercise_archive => gym(request: ExerciseRequest) -> ();
    exercise_history => gym(request: ExerciseRequest) -> ExerciseHistory;
    routine_list => gym() -> Vec<Routine>;
    routine_save => gym(request: RoutineSaveRequest) -> Routine;
    routine_archive => gym(request: RoutineRequest) -> (), then set_reminders;
    gym_suggest => ready(request: GymSuggestRequest) -> GymSuggestion;
    gym_exercise_add => gym(request: GymExerciseAddRequest) -> GymWorkout;
    gym_exercise_remove => gym(request: GymExerciseRemoveRequest) -> GymWorkout;
    guided_show => gym(request: GuidedShowRequest) -> GymWorkout;

    schedule_get => plans(request: ScheduleRequest) -> Schedule;
    schedule_save => plans(request: ScheduleSaveRequest) -> Schedule, then set_reminders;
    schedule_end => plans(request: ScheduleRequest) -> (), then set_reminders;
    plan_get => plans(request: PlanRequest) -> Plan;
    occurrence_change => plans(request: OccurrenceChangeRequest) -> (), then set_reminders;

    analytics_get => progress(request: AnalyticsRequest) -> Analytics;
    recap_get => training(request: RecapRequest) -> Recap;
    training_get => training() -> Training;
    goal_list => goals() -> Goals;
    goal_save => goals(request: GoalSaveRequest) -> Goals, then refresh_widget;
    goal_end => goals(request: GoalRequest) -> Goals, then refresh_widget;
    habit_save => goals(request: HabitSaveRequest) -> Goals;
    habit_archive => goals(request: HabitRequest) -> Goals;
    habit_check => goals(request: HabitCheckRequest) -> Goals;

    personal_get => personal() -> PersonalView;
    personal_save => personal(request: PersonalSaveRequest) -> PersonalView, then refresh_widget;
    program_list => personal() -> Vec<Program>;
    companion_get => companion() -> Companion;
    companion_seen => companion(request: CompanionSeenRequest) -> Companion;

    coach_get => coach() -> CoachView;
    coach_agree => coach(request: CoachAgreeRequest) -> CoachView;
    coach_withdraw => coach() -> CoachView;
    coach_save_plan => coach(request: CoachSavePlanRequest) -> CoachView, then set_reminders;
    coach_end_plan => coach() -> CoachView, then set_reminders;
    coach_review_get => coach(request: CoachAskReviewRequest) -> CoachWorkoutReview;
    coach_review_use => coach(request: CoachWorkoutRequest) -> CoachView;
}

/// Nobody can have one before sign-in.
#[tauri::command]
pub async fn session_current(app: AppHandle, core: State<'_, MobileCore>) -> Reply<Option<ActiveSession>> {
    match core.account() {
        Some(account) => open_session(&account.storage, &android::now(&app).await).await.map_err(failed),
        None => Ok(None),
    }
}

#[tauri::command]
pub async fn gym_start(
    app: AppHandle,
    core: State<'_, MobileCore>,
    request: GymStartRequest,
) -> Reply<ActiveSession> {
    let account = core.signed_in().await.map_err(failed)?;
    let now = android::now(&app).await;
    let session = workouts::gym_start(&account.storage, &now, request).await.map_err(failed)?;
    android::set_reminders(&app, &account).await;
    // For the end of a rest. The workout goes on without waiting for the answer, and also after a refusal.
    tauri::async_runtime::spawn(async move {
        let _ = app.android_platform().notification_permission().await;
    });
    Ok(session)
}

#[tauri::command]
pub async fn gym_set_save(
    app: AppHandle,
    core: State<'_, MobileCore>,
    request: GymSetSaveRequest,
) -> Reply<GymWorkout> {
    let is_new = request.set_id.is_none();
    let account = core.signed_in().await.map_err(failed)?;
    let now = android::now(&app).await;
    let workout = gym::gym_set_save(&account.storage, &now, request).await.map_err(failed)?;
    if is_new && workout.is_open {
        android::show_rest(&app, now.wall_ms, workout.rest_ends_at_ms).await;
    }
    Ok(workout)
}

/// A guided workout loses its rest together with the set or with a pause, and Android must follow.
async fn follow_rest(app: &AppHandle, now_ms: i64, workout: Option<&GymWorkout>) {
    if let Some(workout) = workout
        && workout.is_open
        && workout.session_type == Some(SessionType::GuidedWorkout)
    {
        android::show_rest(app, now_ms, workout.rest_ends_at_ms).await;
    }
}

#[tauri::command]
pub async fn gym_set_delete(
    app: AppHandle,
    core: State<'_, MobileCore>,
    request: GymSetRequest,
) -> Reply<GymWorkout> {
    let account = core.signed_in().await.map_err(failed)?;
    let now = android::now(&app).await;
    let workout = gym::gym_set_delete(&account.storage, &now, request).await.map_err(failed)?;
    follow_rest(&app, now.wall_ms, Some(&workout)).await;
    Ok(workout)
}

#[tauri::command]
pub async fn session_pause(
    app: AppHandle,
    core: State<'_, MobileCore>,
    request: SessionRequest,
) -> Reply<ActiveSession> {
    let account = core.signed_in().await.map_err(failed)?;
    let now = android::now(&app).await;
    let session = workouts::session_pause(&account.storage, &now, request).await.map_err(failed)?;
    follow_rest(&app, now.wall_ms, session.gym.as_ref()).await;
    Ok(session)
}

#[tauri::command]
pub async fn guided_set_done(
    app: AppHandle,
    core: State<'_, MobileCore>,
    request: GuidedSetRequest,
) -> Reply<GymWorkout> {
    let account = core.signed_in().await.map_err(failed)?;
    let now = android::now(&app).await;
    let workout = gym::guided_set_done(&account.storage, &now, request).await.map_err(failed)?;
    follow_rest(&app, now.wall_ms, Some(&workout)).await;
    Ok(workout)
}

#[tauri::command]
pub async fn quick_log_save(
    app: AppHandle,
    core: State<'_, MobileCore>,
    request: QuickLogRequest,
) -> Reply<ActivityDetail> {
    let account = core.signed_in().await.map_err(failed)?;
    let detail = core.quick_log_save(&android::now(&app).await, request).await.map_err(failed)?;
    android::set_reminders(&app, &account).await;
    Ok(detail)
}

/// Only while the guided workout is in front. The interface turns it off again when that screen closes.
#[tauri::command]
pub async fn screen_keep_on(app: AppHandle, request: KeepOnRequest) -> Reply<()> {
    app.android_platform().screen_keep_on(request.on).await.map_err(platform_failed)
}

#[tauri::command]
pub async fn gym_rest(
    app: AppHandle,
    core: State<'_, MobileCore>,
    request: GymRestRequest,
) -> Reply<GymWorkout> {
    let account = core.signed_in().await.map_err(failed)?;
    let now = android::now(&app).await;
    let workout = gym::gym_rest(&account.storage, &now, request).await.map_err(failed)?;
    android::show_rest(&app, now.wall_ms, workout.rest_ends_at_ms).await;
    Ok(workout)
}

async fn status(app: &AppHandle, core: &MobileCore) -> Reply<ReminderStatus> {
    let account = core.signed_in().await.map_err(failed)?;
    let state = app.android_platform().reminder_state().await.map_err(platform_failed)?;
    let now = android::now(app).await;
    let (settings, next_at_ms) = reminders::settings(&account.storage, &now).await.map_err(failed)?;
    Ok(ReminderStatus {
        settings,
        allowed: state.allowed,
        background_restricted: state.background_restricted,
        next_at_ms,
    })
}

#[tauri::command]
pub async fn reminder_status(app: AppHandle, core: State<'_, MobileCore>) -> Reply<ReminderStatus> {
    status(&app, &core).await
}

#[tauri::command]
pub async fn reminder_update(
    app: AppHandle,
    core: State<'_, MobileCore>,
    request: ReminderSettings,
) -> Reply<ReminderStatus> {
    let account = core.signed_in().await.map_err(failed)?;
    let now = android::now(&app).await;
    reminders::reminder_update(&account.storage, &now, request).await.map_err(failed)?;
    android::set_reminders(&app, &account).await;
    status(&app, &core).await
}

#[tauri::command]
pub async fn reminder_ask_permission(app: AppHandle, core: State<'_, MobileCore>) -> Reply<ReminderStatus> {
    // The answer is read from the phone again, because the channel can also be off.
    app.android_platform().notification_permission().await.map_err(platform_failed)?;
    status(&app, &core).await
}

#[tauri::command]
pub async fn phone_page_open(
    app: AppHandle,
    core: State<'_, MobileCore>,
    request: PhonePageRequest,
) -> Reply<()> {
    let page = match request.page {
        PhonePage::Policy => return data_commands::policy_open(&app, &core).await,
        PhonePage::Notifications => "NOTIFICATIONS",
        PhonePage::App => "APP",
        PhonePage::Location => "LOCATION",
    };
    let opened: Result<(), PlatformError> = app.android_platform().phone_page_open(page).await;
    opened.map_err(platform_failed)
}
