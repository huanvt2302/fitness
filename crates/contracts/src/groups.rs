//! Groups, challenges, events and notifications (F18 to F20), the journey (F16) and the widget (F17).

use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use crate::{Person, UserCard};

// Groups (F18)

dto!(
    /// `name` is `null` after the operator removed it.
    GroupRef { id: Uuid, name: Option<String> }
);
dto!(GroupCard {
    id: Uuid,
    name: Option<String>,
    is_owner: bool,
    /// Joined people that the viewer can see, themselves included.
    member_count: i64,
});
dto!(GroupInvite {
    id: Uuid,
    name: Option<String>,
    owner: UserCard,
    member_count: i64,
    invited_at_ms: i64,
});
dto!(Groups { groups: Vec<GroupCard>, invites: Vec<GroupInvite>, declined: Vec<GroupInvite> });
dto!(
    /// `savedAtMs` is set when the phone is offline and shows the saved copy.
    GroupsView { lists: Groups, saved_at_ms: Option<i64> }
);
dto!(GroupDetail {
    id: Uuid,
    name: Option<String>,
    owner: UserCard,
    is_owner: bool,
    /// Without people in a block with the viewer. By name.
    members: Vec<Person>,
    /// Only for the owner, otherwise empty. A declined invitation still looks open.
    invited: Vec<Person>,
    challenges: Vec<Challenge>,
    events: Vec<GroupEvent>,
});
dto!(GroupView { group: GroupDetail, saved_at_ms: Option<i64> });
request!(GroupRequest { group_id: Uuid });
request!(GroupPageRequest { group_id: Uuid, cursor: Option<String> });
request!(GroupCreateRequest { name: String });
request!(GroupRenameRequest { group_id: Uuid, name: String });
request!(GroupPersonRequest { group_id: Uuid, user_id: Uuid });
request!(GroupAnswerRequest { group_id: Uuid, accept: bool });

// Challenges (F19)

choice!(ChallengeKind { Workouts, ActiveMinutes, RunDistance });
impl From<ChallengeKind> for fitness_domain::challenge::ChallengeKind {
    fn from(kind: ChallengeKind) -> Self {
        match kind {
            ChallengeKind::Workouts => Self::Workouts,
            ChallengeKind::ActiveMinutes => Self::ActiveMinutes,
            ChallengeKind::RunDistance => Self::RunDistance,
        }
    }
}
dto!(
    /// Workouts, whole minutes or whole metres. Nothing else about an activity is ever sent.
    ChallengeNumber { user: UserCard, value: u32, shared_at_ms: i64 }
);
dto!(Challenge {
    id: Uuid,
    creator: UserCard,
    title: String,
    kind: ChallengeKind,
    target: u32,
    /// `YYYY-MM-DD`, both inclusive.
    start_date: String,
    end_date: String,
    /// By name, never by value.
    numbers: Vec<ChallengeNumber>,
    can_delete: bool,
});
request!(ChallengeCreateRequest {
    group_id: Uuid,
    title: String,
    kind: ChallengeKind,
    target: u32,
    start_date: String,
    end_date: String,
});
request!(ChallengeRequest { group_id: Uuid, challenge_id: Uuid });
request!(
    /// `value` is the one that the person saw in the preview.
    ChallengeShareRequest { group_id: Uuid, challenge_id: Uuid, value: u32 }
);
dto!(
    /// Counted on this phone. Nothing is sent by asking for it.
    ChallengePreview {
        value: u32,
        /// Workouts from Health Connect in this time. They are never part of `value`.
        left_out_imported: u32,
        /// Runs without a distance, for `RUN_DISTANCE`.
        without_distance: u32,
        /// Today is within the time for sharing.
        is_open: bool,
    }
);

// Events (F20)

choice!(EventAnswer { Going, Maybe, NotGoing });
dto!(EventPerson { user: UserCard, answer: EventAnswer });
dto!(GroupEvent {
    id: Uuid,
    creator: UserCard,
    title: String,
    place: Option<String>,
    note: Option<String>,
    starts_at_ms: i64,
    /// By name. The viewer's own answer is among them.
    answers: Vec<EventPerson>,
    can_change: bool,
    can_delete: bool,
});
request!(
    /// Without `eventId` a new event is made.
    EventSaveRequest {
        group_id: Uuid,
        event_id: Option<Uuid>,
        title: String,
        place: Option<String>,
        note: Option<String>,
        starts_at_ms: i64,
    }
);
request!(EventRequest { group_id: Uuid, event_id: Uuid });
request!(
    /// `null` takes the answer back.
    EventAnswerRequest { group_id: Uuid, event_id: Uuid, answer: Option<EventAnswer> }
);

// Notifications

choice!(NotificationKind {
    FriendRequest,
    FriendAccepted,
    PostComment,
    PostReaction,
    GroupInvite,
    GroupJoined,
    GroupOwner,
    GroupPost,
    ChallengeNew,
    EventNew,
    EventChanged,
    EventCancelled,
});
dto!(SocialNotification {
    id: Uuid,
    kind: NotificationKind,
    actor: UserCard,
    /// By kind: the actor, a post, a group, a challenge or an event.
    target_id: Uuid,
    /// For every kind about a group.
    group: Option<GroupRef>,
    /// The title of the challenge or event.
    title: Option<String>,
    created_at_ms: i64,
    is_new: bool,
});
dto!(
    /// Counts up to 99.
    UnreadCount { count: i64 }
);
request!(NotificationsSeenRequest { until_ms: i64 });

// Journey (F16). Stays on the phone.

choice!(MilestoneKind { FirstWorkout, WorkoutsTotal, RunDistance, RunDistanceTotal, WeeksInARow });
dto!(Milestone {
    kind: MilestoneKind,
    /// Workouts, metres or weeks.
    value: i64,
    date: String,
    session_id: Uuid,
});
dto!(JourneyPhoto { post_id: Uuid, media_id: Uuid, width: i32, height: i32, date: String });
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct JourneyMonth {
    /// `YYYY-MM`
    pub month: String,
    pub workouts: u32,
    pub active_ms: i64,
    pub distance_m: Option<f64>,
    /// Workouts with a distance that nobody knows, as in `PeriodTotals`.
    pub without_distance: u32,
    pub milestones: Vec<Milestone>,
    pub photos: Vec<JourneyPhoto>,
}
request!(
    /// Months before this one, `YYYY-MM`. `null` starts with the newest.
    JourneyRequest { before: Option<String> }
);
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Journey {
    pub months: Vec<JourneyMonth>,
    pub next_before: Option<String>,
    /// When the list of photos was last read from the server. `null` when never.
    pub photos_read_at_ms: Option<i64>,
}

// Widget (F17)

request!(WidgetSettings { show_companion: bool, show_week: bool, show_plan: bool });
dto!(WidgetStatus {
    settings: WidgetSettings,
    /// This home screen lets the app offer the widget.
    can_add: bool,
    /// Widgets on the home screen now.
    placed: u32,
});
