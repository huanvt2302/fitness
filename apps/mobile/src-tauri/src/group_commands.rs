//! Commands for groups, challenges, events, notifications and the journey.

use fitness_contracts::*;
use fitness_mobile_core::{MobileCore, journey};
use tauri::{AppHandle, State};

use crate::{
    android,
    commands::{Reply, failed},
};

/// `command => method of the core`. With `now`, the method also gets the time and the day of this phone.
macro_rules! forward {
    ($($command:ident => $method:ident($($request:ident: $kind:ty)?) -> $answer:ty;)+) => { $(
        #[tauri::command]
        pub async fn $command(core: State<'_, MobileCore>, $($request: $kind)?) -> Reply<$answer> {
            core.$method($($request)?).await.map_err(failed)
        }
    )+ };
    (now; $($command:ident => $method:ident($($request:ident: $kind:ty)?) -> $answer:ty;)+) => { $(
        #[tauri::command]
        pub async fn $command(
            app: AppHandle,
            core: State<'_, MobileCore>,
            $($request: $kind)?
        ) -> Reply<$answer> {
            core.$method(&android::now(&app).await, $($request)?).await.map_err(failed)
        }
    )+ };
}

forward! {
    group_list => group_list() -> GroupsView;
    group_get => group_get(request: GroupRequest) -> GroupView;
    group_create => group_create(request: GroupCreateRequest) -> GroupDetail;
    group_rename => group_rename(request: GroupRenameRequest) -> GroupDetail;
    group_delete => group_delete(request: GroupRequest) -> ();
    group_leave => group_leave(request: GroupRequest) -> ();
    group_answer => group_answer(request: GroupAnswerRequest) -> ();
    group_invite => group_invite(request: GroupPersonRequest) -> GroupDetail;
    group_remove => group_remove(request: GroupPersonRequest) -> GroupDetail;
    group_hand_over => group_hand_over(request: GroupPersonRequest) -> GroupDetail;
    group_posts => group_posts(request: GroupPageRequest) -> Page<Post>;

    challenge_delete => challenge_delete(request: ChallengeRequest) -> GroupDetail;
    challenge_take_back => challenge_take_back(request: ChallengeRequest) -> GroupDetail;

    event_save => event_save(request: EventSaveRequest) -> GroupDetail;
    event_delete => event_delete(request: EventRequest) -> GroupDetail;
    event_answer => event_answer(request: EventAnswerRequest) -> GroupDetail;

    notification_list => notification_list(request: PageRequest) -> Page<SocialNotification>;
    notification_unread => notification_unread() -> UnreadCount;
    notification_seen => notification_seen(request: NotificationsSeenRequest) -> ();

    coach_service => coach_service() -> AiStatus;
    ai_settings_get => ai_settings_get() -> AiSettings;
    ai_settings_save => ai_settings_save(request: AiSettingsRequest) -> AiSettings;
    ai_models => ai_models(request: AiModelsRequest) -> Vec<AiModel>;
    ai_test => ai_test() -> AiTest;
}

forward! { now;
    challenge_create => challenge_create(request: ChallengeCreateRequest) -> GroupDetail;
    challenge_preview => challenge_preview(request: ChallengeRequest) -> ChallengePreview;
    challenge_share => challenge_share(request: ChallengeShareRequest) -> GroupDetail;
    journey_read_photos => journey_read_photos() -> ();
    coach_ask_plan => coach_ask_plan(request: CoachAskPlanRequest) -> CoachDraft;
    coach_review_ask => coach_review_ask(request: CoachAskReviewRequest) -> CoachWorkoutReview;
}

#[tauri::command]
pub async fn journey_get(core: State<'_, MobileCore>, request: JourneyRequest) -> Reply<Journey> {
    let account = core.signed_in().await.map_err(failed)?;
    journey::journey_get(&account.storage, request).await.map_err(failed)
}
