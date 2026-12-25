# Phase 6: shared design

On 2026-12-25 the owner asked to build all remaining phases without waiting. That is taken as approval to build Phase 6. The owner has not reviewed these documents and can change any point later. The roadmap wanted this phase "chosen from beta feedback"; there is none yet, so each feature is kept to its smallest useful form.

It covers F16 (015-journey), F17 (016-widget), F18 (017-groups), F19 (018-challenges), F20 (019-events) and a list of notifications inside the app. This file wins over the five specifications where they differ. Phases 2 to 5 are built before it. If they name a file or function differently, keep their name and this design's behavior.

**Checked while writing**: the API migration ran after 0001 to 0004 in PostgreSQL 14 (production uses 17), with trials of members, an invited person, a block, a deletion request and a deleted group. The phone migration ran in SQLite 3.54 after 0001 to 0007. The Rust types compiled in a copy of `crates/contracts`. The rules have not been run.

## Decisions

| # | Decision | Reason |
|---|---|---|
| J1 | A group has one owner. Only the owner invites, and only their own friends. There are no admins, links or codes | "Private, invite only, among friends" with one simple rule |
| J2 | Members need not be friends of each other. Before joining, the app says that all members see one's name, picture, username and what one shares in the group | Otherwise a group of five would need ten friendships. Bio, activities and other posts stay for friends only |
| J3 | A post can be for one group. The group is chosen before publishing and never changes. Later the author can only switch between that group and "Only me" | Comments were written for the group. Moving the post to friends would show them to other people |
| J4 | Group posts appear in the group. The feed keeps friends' posts, and one's own | The installed app needs no change, and nobody meets a stranger's post in the feed |
| J5 | A block between two members hides each from the other, and both stay. A block between the owner and a member ends the membership | A third person's group should not break, but nobody has to be in a group run by someone they blocked |
| J6 | Who leaves a group takes along what they made there: posts become "Only me", their challenges and events are deleted, and so are their numbers and answers | One rule for leaving, removal, blocks and account deletion |
| J7 | Deleting an account deletes the groups that it owns. The app names them first and offers to hand them over | An automatic new owner would be chosen without consent |
| J8 | A challenge has no ranking. Numbers are listed by name, each with the target | The constitution forbids ranking bodies and pressure to train daily |
| J9 | A number is sent only when the person taps "Share this number" after a preview. It is never renewed by itself. There is no "join" step | Each value leaves the phone by a choice. Nobody has to check in |
| J10 | Workouts imported from Health Connect are never part of a shared number | [PRIVACY_MODEL.md](../docs/PRIVACY_MODEL.md) says that imported health records are never shared, also not as a sum |
| J11 | A challenge cannot be edited, only deleted | People agreed to share a number for this goal and these days |
| J12 | "Add to my plan" opens the plan form filled in from the event. The plan is not linked to the event | Reminders of Phase 2 then work in airplane mode, and a change by someone else never changes one's own plan |
| J13 | Notifications are a list that the app asks for. There is no push, no background request and no setting for kinds | Push needs a Firebase project from the owner. A quiet list needs no switches |
| J14 | The widget is made with `RemoteViews`, not Jetpack Glance as [ANDROID_INTEGRATION.md](../docs/ANDROID_INTEGRATION.md) proposed | Two lines of text and a bar need no Compose compiler and no new dependency |
| J15 | The widget never shows a photo or anything of another person | Anyone who sees the home screen would see it, and the widget cannot ask the server before each view, as the constitution demands for posts. The owner can decide otherwise ([questions](#only-the-owner-can-do)) |
| J16 | The journey is private and has no sharing. Milestones are calculated each time and never stored | No second copy that can be wrong after a record is changed |
| J17 | The API never sends `SELECTED_GROUP` | The installed app would fail to read the whole page. See [Installed apps](#installed-apps) |
| J18 | Changes in groups need a connection and are not queued. The last seen state of each group is readable offline | A queued invitation or number could arrive after the person changed their mind |

## Limits

| What | Limit | Error at the limit |
|---|---|---|
| Groups owned by one person | 5 | 409 `group`/`limit` |
| Groups that a person is in, own ones included | 20 | 409 `groups`/`limit` |
| People in a group, open and declined invitations included, withdrawn ones not | 30 | 409 `members`/`limit` |
| Challenges of a group that have not ended (UTC date) | 5 | 409 `challenge`/`limit` |
| Events of a group that have not begun | 20 | 409 `event`/`limit` |
| Group name; title; place; note | 50; 60; 100; 300 characters | 422 `<field>`/`tooLong` |
| Rate for each person: invitations; new groups, challenges and events together; group posts | 50 a day; 30 a day; as other posts | 429 |

Two new `Limit` values: `GroupInvite` (50, DAY) and `GroupItem` (30, DAY). Everything else uses `Write` and `Read`.

## Migrations

`services/api/migrations/0005_groups.sql`:

```sql
-- F18 to F20 and the list of notifications. See specs/phase-6-design.md.

CREATE TABLE groups (
  id uuid PRIMARY KEY,
  owner_id uuid NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
  -- NULL after the operator removed the name.
  name text CHECK (char_length(name) BETWEEN 1 AND 50),
  created_at timestamptz NOT NULL DEFAULT now(),
  updated_at timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX groups_owner_idx ON groups (owner_id);

-- The owner is a member too. DECLINED looks like INVITED to the owner.
CREATE TABLE group_members (
  group_id uuid NOT NULL REFERENCES groups(id) ON DELETE CASCADE,
  user_id uuid NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
  status text NOT NULL CHECK (status IN ('INVITED','DECLINED','JOINED')),
  -- The owner took back an invitation that had been declined.
  withdrawn_at timestamptz,
  created_at timestamptz NOT NULL DEFAULT now(),
  joined_at timestamptz,
  PRIMARY KEY (group_id, user_id),
  CHECK ((status = 'JOINED') = (joined_at IS NOT NULL)),
  CHECK (withdrawn_at IS NULL OR status = 'DECLINED')
);
CREATE INDEX group_members_user_idx ON group_members (user_id, status);

-- Not a foreign key: a post stays bound to its group after the group is gone, so that it can never be opened to
-- other people together with comments that were written for the group.
ALTER TABLE posts ADD COLUMN group_id uuid;
ALTER TABLE posts ADD CONSTRAINT posts_group_check CHECK (
  CASE WHEN group_id IS NULL THEN visibility <> 'SELECTED_GROUP'
       ELSE visibility IN ('ONLY_ME','SELECTED_GROUP') END);
CREATE INDEX posts_group_idx ON posts (group_id, published_at DESC, id DESC) WHERE group_id IS NOT NULL;

CREATE TABLE challenges (
  id uuid PRIMARY KEY,
  group_id uuid NOT NULL REFERENCES groups(id) ON DELETE CASCADE,
  creator_id uuid NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
  title text NOT NULL CHECK (char_length(title) BETWEEN 1 AND 60),
  kind text NOT NULL CHECK (kind IN ('WORKOUTS','ACTIVE_MINUTES','RUN_DISTANCE')),
  target integer NOT NULL CHECK (target > 0),
  start_date date NOT NULL,
  end_date date NOT NULL,
  created_at timestamptz NOT NULL DEFAULT now(),
  CHECK (end_date BETWEEN start_date AND start_date + 91)
);
CREATE INDEX challenges_group_idx ON challenges (group_id, end_date);

-- One number that a person chose to share after a preview. The only value about activity on the server.
CREATE TABLE challenge_numbers (
  challenge_id uuid NOT NULL REFERENCES challenges(id) ON DELETE CASCADE,
  user_id uuid NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
  value integer NOT NULL CHECK (value BETWEEN 0 AND 10000000),
  shared_at timestamptz NOT NULL DEFAULT now(),
  PRIMARY KEY (challenge_id, user_id)
);

CREATE TABLE group_events (
  id uuid PRIMARY KEY,
  group_id uuid NOT NULL REFERENCES groups(id) ON DELETE CASCADE,
  creator_id uuid NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
  title text NOT NULL CHECK (char_length(title) BETWEEN 1 AND 60),
  place text CHECK (char_length(place) BETWEEN 1 AND 100),
  note text CHECK (char_length(note) BETWEEN 1 AND 300),
  starts_at timestamptz NOT NULL,
  created_at timestamptz NOT NULL DEFAULT now(),
  updated_at timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX group_events_group_idx ON group_events (group_id, starts_at);

CREATE TABLE event_answers (
  event_id uuid NOT NULL REFERENCES group_events(id) ON DELETE CASCADE,
  user_id uuid NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
  answer text NOT NULL CHECK (answer IN ('GOING','MAYBE','NOT_GOING')),
  answered_at timestamptz NOT NULL DEFAULT now(),
  PRIMARY KEY (event_id, user_id)
);

-- Holds IDs only. Names and titles are read, and access is checked, each time the list is shown.
CREATE TABLE notifications (
  id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  recipient_id uuid NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
  actor_id uuid NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
  kind text NOT NULL CHECK (kind IN ('FRIEND_REQUEST','FRIEND_ACCEPTED','POST_COMMENT','POST_REACTION',
    'GROUP_INVITE','GROUP_JOINED','GROUP_OWNER','GROUP_POST','CHALLENGE_NEW','EVENT_NEW','EVENT_CHANGED',
    'EVENT_CANCELLED')),
  -- By kind: the actor, a post, a group, a challenge or an event.
  target_id uuid NOT NULL,
  created_at timestamptz NOT NULL DEFAULT now(),
  UNIQUE (recipient_id, kind, actor_id, target_id),
  CHECK (recipient_id <> actor_id)
);
CREATE INDEX notifications_recipient_idx ON notifications (recipient_id, created_at DESC, id DESC);
ALTER TABLE profiles ADD COLUMN notifications_seen_at timestamptz NOT NULL DEFAULT now();

ALTER TABLE content_reports DROP CONSTRAINT content_reports_target_kind_check;
ALTER TABLE content_reports ADD CONSTRAINT content_reports_target_kind_check
  CHECK (target_kind IN ('USER','POST','COMMENT','GROUP','CHALLENGE','EVENT'));

CREATE FUNCTION is_group_member(in_group uuid, person uuid) RETURNS boolean
LANGUAGE sql STABLE AS $$
  SELECT EXISTS (
    SELECT 1 FROM group_members m JOIN profiles u ON u.id = m.user_id
    WHERE m.group_id = in_group AND m.user_id = person AND m.status = 'JOINED'
      AND u.deletion_requested_at IS NULL);
$$;

-- For everything that a member made in a group: posts, challenges, events, numbers and answers.
CREATE FUNCTION can_view_in_group(viewer uuid, in_group uuid, maker uuid) RETURNS boolean
LANGUAGE sql STABLE AS $$
  SELECT is_group_member(in_group, viewer) AND is_group_member(in_group, maker) AND NOT is_blocked(viewer, maker);
$$;

-- Adds the audience SELECTED_GROUP. The rest is unchanged.
CREATE OR REPLACE FUNCTION can_view_post(viewer uuid, target uuid) RETURNS boolean
LANGUAGE sql STABLE AS $$
  SELECT EXISTS (
    SELECT 1 FROM posts p
    WHERE p.id = target
      AND p.deleted_at IS NULL
      AND p.removed_by_moderation_at IS NULL
      AND (
        p.author_id = viewer
        OR (p.visibility = 'SELECTED_GROUP' AND can_view_in_group(viewer, p.group_id, p.author_id))
        OR (
          EXISTS (SELECT 1 FROM profiles a WHERE a.id = p.author_id AND a.deletion_requested_at IS NULL)
          AND p.visibility IN ('FRIENDS','CLOSE_FRIENDS')
          AND NOT is_blocked(viewer, p.author_id)
          AND EXISTS (
            SELECT 1 FROM friendships f
            WHERE f.status = 'ACCEPTED'
              AND f.user_low = LEAST(viewer, p.author_id)
              AND f.user_high = GREATEST(viewer, p.author_id))
          AND (p.visibility = 'FRIENDS' OR EXISTS (
            SELECT 1 FROM close_friends c
            WHERE c.owner_id = p.author_id AND c.member_id = viewer))
        )
      )
  );
$$;

-- A notification is shown only while its reason is still true and visible.
CREATE FUNCTION can_view_notification(n notifications) RETURNS boolean
LANGUAGE sql STABLE AS $$
  SELECT NOT is_blocked(n.recipient_id, n.actor_id)
    AND EXISTS (SELECT 1 FROM profiles a WHERE a.id = n.actor_id AND a.deletion_requested_at IS NULL)
    AND CASE n.kind
      WHEN 'FRIEND_REQUEST' THEN EXISTS (
        SELECT 1 FROM friendships f WHERE f.status = 'PENDING' AND f.requested_by = n.actor_id
          AND f.user_low = LEAST(n.recipient_id, n.actor_id) AND f.user_high = GREATEST(n.recipient_id, n.actor_id))
      WHEN 'FRIEND_ACCEPTED' THEN EXISTS (
        SELECT 1 FROM friendships f WHERE f.status = 'ACCEPTED'
          AND f.user_low = LEAST(n.recipient_id, n.actor_id) AND f.user_high = GREATEST(n.recipient_id, n.actor_id))
      WHEN 'POST_COMMENT' THEN can_view_post(n.recipient_id, n.target_id) AND EXISTS (
        SELECT 1 FROM comments c JOIN posts p ON p.id = c.post_id
        WHERE c.post_id = n.target_id AND c.author_id = n.actor_id AND c.removed_by_moderation_at IS NULL
          AND (p.group_id IS NULL OR is_group_member(p.group_id, n.actor_id)))
      WHEN 'POST_REACTION' THEN can_view_post(n.recipient_id, n.target_id) AND EXISTS (
        SELECT 1 FROM reactions r JOIN posts p ON p.id = r.post_id
        WHERE r.post_id = n.target_id AND r.user_id = n.actor_id
          AND (p.group_id IS NULL OR is_group_member(p.group_id, n.actor_id)))
      WHEN 'GROUP_INVITE' THEN EXISTS (
        SELECT 1 FROM group_members m WHERE m.group_id = n.target_id AND m.user_id = n.recipient_id
          AND m.status = 'INVITED')
      WHEN 'GROUP_JOINED' THEN can_view_in_group(n.recipient_id, n.target_id, n.actor_id)
      WHEN 'GROUP_OWNER' THEN EXISTS (
        SELECT 1 FROM groups g WHERE g.id = n.target_id AND g.owner_id = n.recipient_id)
      WHEN 'GROUP_POST' THEN EXISTS (
        SELECT 1 FROM posts p WHERE p.group_id = n.target_id AND p.author_id = n.actor_id
          AND can_view_post(n.recipient_id, p.id))
      WHEN 'CHALLENGE_NEW' THEN EXISTS (
        SELECT 1 FROM challenges c WHERE c.id = n.target_id
          AND can_view_in_group(n.recipient_id, c.group_id, c.creator_id))
      WHEN 'EVENT_CANCELLED' THEN is_group_member(n.target_id, n.recipient_id)
      ELSE EXISTS (
        SELECT 1 FROM group_events e WHERE e.id = n.target_id
          AND can_view_in_group(n.recipient_id, e.group_id, e.creator_id))
    END;
$$;
```

- `posts.group_id` has no foreign key on purpose (J3).
- The check on `posts` also protects a post if the API is set back to the version before: its late change to `FRIENDS` fails instead of opening a group post.
- If the API is set back to the version before, the database still decides correctly who sees a group post, because the functions are in the database. But that version shows the author "Only me" for such a post. Going back is therefore for emergencies, and `docs/PRODUCTION_SERVER.md` says so: afterwards run `UPDATE posts SET visibility = 'ONLY_ME', privacy_revision = privacy_revision + 1 WHERE visibility = 'SELECTED_GROUP'`, so that the display is true.
- The test helper `add_post` in `matrix.rs` inserts `SELECTED_GROUP` without a group today. It needs one now.

`crates/mobile-core/migrations/0008_groups_journey_widget.sql`:

```sql
-- Tables of Phase 6 (specs/phase-6-design.md).

-- With a group, the audience is that group and `visibility` stays ONLY_ME. A version of the app that does not
-- know groups would then send a private post, and not one for too many people.
ALTER TABLE pending_uploads ADD COLUMN group_id TEXT;

-- One's own posts for the journey. A copy of what the server has, deleted at sign-out.
CREATE TABLE own_posts (
  post_id TEXT PRIMARY KEY,
  media_id TEXT NOT NULL,
  width INTEGER NOT NULL,
  height INTEGER NOT NULL,
  published_at_ms INTEGER NOT NULL,
  -- In the zone that the phone had when the copy was made.
  local_date TEXT NOT NULL
);
CREATE INDEX own_posts_by_date ON own_posts (local_date);

-- No row means: the widget shows nothing about the person.
CREATE TABLE widget_settings (
  id INTEGER PRIMARY KEY CHECK (id = 1),
  show_week INTEGER NOT NULL CHECK (show_week IN (0,1)),
  show_plan INTEGER NOT NULL CHECK (show_plan IN (0,1))
);
```

`own_posts` is emptied where `social_cache` is: at sign-out and when a session ends by itself. `widget_settings` stays with the account.

## Types

New file `crates/contracts/src/groups.rs`. The macros `dto!`, `request!` and `choice!` move from `social.rs` to `macros.rs`, which `lib.rs` includes first with `#[macro_use]`. The macros that Phase 5 put into `lib.rs` stay. `lib.rs` gets `pub mod groups; pub use groups::*;`.

```rust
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

request!(WidgetSettings { show_week: bool, show_plan: bool });
dto!(WidgetStatus {
    settings: WidgetSettings,
    /// This home screen lets the app offer the widget.
    can_add: bool,
    /// Widgets on the home screen now.
    placed: u32,
});
```

Changes in `social.rs`:

```rust
PostVisibility { OnlyMe, SelectedGroup, CloseFriends, Friends }   // `ALL` gets four values
ReportTarget { User, Post, Comment, Group, Challenge, Event }
// Post, last field:           #[serde(default)] group: Option<GroupRef>,
// PublishRequest, last field: #[serde(default)] group_id: Option<Uuid>,

impl Post {
    /// The server never sends `SELECTED_GROUP`, because an app from before Phase 6 could not read the whole answer.
    /// It leaves `visibility` out instead. Call this on every post of an answer before anything else.
    pub fn name_group_audience(&mut self) {
        if self.privacy_revision.is_some() && self.visibility.is_none() && self.group.is_some() {
            self.visibility = Some(PostVisibility::SelectedGroup);
        }
    }
}
```

The place of `SELECTED_GROUP` between the others never matters, because a post for a group has only two possible audiences (J3).

In `rest.rs`, `CreatePostBody` gets `#[serde(default, skip_serializing_if = "Option::is_none")] group_id: Option<Uuid>`. New:

```rust
// Phase 6. The phone chooses the IDs.

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CreateGroupBody {
    pub id: Uuid,
    pub name: String,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GroupNameBody {
    pub name: String,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CreateChallengeBody {
    pub id: Uuid,
    pub title: String,
    pub kind: ChallengeKind,
    pub target: u32,
    pub start_date: String,
    pub end_date: String,
}

/// The only value about activity that the API accepts.
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChallengeNumberBody {
    pub value: u32,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EventBody {
    /// Only for a new event.
    #[serde(default)]
    pub id: Option<Uuid>,
    pub title: String,
    #[serde(default)]
    pub place: Option<String>,
    #[serde(default)]
    pub note: Option<String>,
    pub starts_at_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EventAnswerBody {
    pub answer: EventAnswer,
}
```

## Commands

```rust
"group_list": () => GroupsView,
"group_get": GroupRequest => GroupView,
"group_create": GroupCreateRequest => GroupDetail,
"group_rename": GroupRenameRequest => GroupDetail,
"group_delete": GroupRequest => (),
"group_leave": GroupRequest => (),
"group_answer": GroupAnswerRequest => (),
"group_invite": GroupPersonRequest => GroupDetail,
"group_remove": GroupPersonRequest => GroupDetail,
"group_hand_over": GroupPersonRequest => GroupDetail,
"group_posts": GroupPageRequest => Page<Post>,
"challenge_create": ChallengeCreateRequest => GroupDetail,
"challenge_delete": ChallengeRequest => GroupDetail,
"challenge_preview": ChallengeRequest => ChallengePreview,
"challenge_share": ChallengeShareRequest => GroupDetail,
"challenge_take_back": ChallengeRequest => GroupDetail,
"event_save": EventSaveRequest => GroupDetail,
"event_delete": EventRequest => GroupDetail,
"event_answer": EventAnswerRequest => GroupDetail,
"notification_list": PageRequest => Page<SocialNotification>,
"notification_unread": () => UnreadCount,
"notification_seen": NotificationsSeenRequest => (),
"journey_get": JourneyRequest => Journey,
"journey_read_photos": () => (),
"widget_status": () => WidgetStatus,
"widget_update": WidgetSettings => WidgetStatus,
"widget_add": () => (),
```

All need `core.signed_in()`. `journey_get`, `challenge_preview`, `widget_status`, `widget_update` and `widget_add` work without a connection. `group_list` and `group_get` answer the saved copy when offline. Everything else answers `OFFLINE`.

## API

Base `/api/v1`. Every route uses `Member`. "In the group" means `is_group_member`. A group that the person is not in, or that does not exist, is 404 for every route, also for someone who is only invited. Routes that answer `GroupDetail` answer 200, or 201 when they create.

| Route | Request to response | Rule |
|---|---|---|
| `GET /groups` | `Groups` | One's own groups by name; open invitations, newest first, at most 50 |
| `POST /groups` | `CreateGroupBody` to `GroupDetail` | The same ID and owner again returns the group. An ID that exists otherwise, or that any post names, gives 409 without fields |
| `GET /groups/{id}` | `GroupDetail` | In the group |
| `PATCH /groups/{id}` | `GroupNameBody` to `GroupDetail` | Owner. Another member gets 403 |
| `DELETE /groups/{id}` | 204 | Owner; member 403 |
| `POST /groups/{id}/accept` | `GroupDetail` | Open invitation; already in the group is harmless; otherwise 404 |
| `POST /groups/{id}/decline` | 204 | The same. Declining again is harmless. A member gets 404 |
| `DELETE /groups/{id}/membership` | 204 | Leaves. The owner gets 409 `group`/`owner`. Not in the group: 204 |
| `PUT /groups/{id}/members/{userId}` | `GroupDetail` | Owner; member 403. The person must be a current friend, otherwise 404. Already in the group or invited is harmless |
| `DELETE /groups/{id}/members/{userId}` | `GroupDetail` | Owner; member 403. Takes back an invitation or removes a member. Nobody there is harmless. Oneself: 409 `group`/`owner` |
| `POST /groups/{id}/owner/{userId}` | `GroupDetail` | Owner; member 403. The other must be in the group, otherwise 404. Owns 5 already: 409 `userId`/`cannotOwn` (G7) |
| `GET /groups/{id}/posts?cursor=` | `Page<Post>` | In the group. `can_view_post` for each; hidden posts left out |
| `POST /groups/{id}/challenges` | `CreateChallengeBody` to `GroupDetail` | In the group |
| `DELETE /challenges/{id}` | `GroupDetail` | Creator or group owner; others who see it 403 |
| `PUT`, `DELETE /challenges/{id}/number` | `ChallengeNumberBody` to `GroupDetail` | Sees the challenge. `PUT` only while it is open |
| `POST /groups/{id}/events` | `EventBody` with `id` to `GroupDetail` | In the group |
| `PUT /events/{id}` | `EventBody` without `id` to `GroupDetail` | Creator; others who see it 403 |
| `DELETE /events/{id}` | `GroupDetail` | Creator or group owner; others who see it 403 |
| `PUT`, `DELETE /events/{id}/answer` | `EventAnswerBody` to `GroupDetail` | Sees the event, and it has not begun, otherwise 409 `event`/`past`. Taking back is always possible |
| `GET /notifications?cursor=` | `Page<SocialNotification>` | One's own, newest first by (`created_at`, `id`) |
| `GET /notifications/unread` | `UnreadCount` | |
| `PUT /notifications/seen` | `NotificationsSeenRequest`, 204 | Moves the mark forward only, never past now |

"Sees" a challenge or event is `can_view_in_group(viewer, group_id, creator_id)`. Otherwise 404. A repeated `POST` with the same ID, group and creator returns the group; an ID in other use gives 409 without fields, after all other checks (R30).

**Changes to existing routes**

- `POST /posts`: `SELECTED_GROUP` needs `groupId`, else 422 `groupId`/`required`. A `groupId` with another audience is 422 `groupId`/`invalid`. The author must be in the group, else 422 `groupId`/`notMember`; this is checked in the same transaction with `SELECT … FROM group_members … FOR SHARE`, so that leaving and posting cannot cross. An ID that already belongs to a post of this author gives back the stored post first, so a repeated request after leaving is answered like the first one.
- `PATCH /posts/{id}`: for a post with a `group_id` only `ONLY_ME` and `SELECTED_GROUP` are accepted, for others everything but `SELECTED_GROUP`. Otherwise 422 `visibility`/`groupFixed`, before the revisions are looked at. Back to `SELECTED_GROUP` is a wider choice (C18) and needs membership, checked as above and before the post is locked.
- `PATCH /me`: `SELECTED_GROUP` as default audience is 422 `defaultVisibility`/`invalid`.
- `Post.group` is given when the viewer is in the group. `visibility` is `null` for a post whose audience is a group, also for its author; the author still gets both revisions.
- `writer_shown!` gets one more condition: `AND (p.group_id IS NULL OR u.id = $1 OR (is_group_member(p.group_id, $1) AND (u.id = p.author_id OR is_group_member(p.group_id, u.id))))`. `$1` must be in the group too: an author who has left still sees the own post, but only their own words below it. The same condition is in `can_view_notification` for `POST_COMMENT` and `POST_REACTION`. Comments and reactions of someone who left disappear with them and return if they join again.
- `GET /feed` and `GET /users/{id}/posts` do not change. The query `NEWEST` already leaves out other people's group posts and holds one's own.

## Rules

### Groups (`services/api/src/groups.rs`)

- G1. Every change locks in this order: profiles by ID, as `Pair::lock` does, then groups by ID with `FOR UPDATE`, then the rest. Inviting, accepting, handing over and blocking lock both profiles first. Creating a group locks one's own profile, for the limit.
- G2. **Declining is private**, as with friend requests (R17). The row becomes `DECLINED`, and the owner still sees an open invitation. Taking it back sets `withdrawn_at`. Inviting again clears it and keeps `created_at`, so it cannot extend the silence; the person sees nothing. `GET /groups` gives a person their own `DECLINED` rows that are not withdrawn as `declined`, and `POST …/accept` works on them too, because a wrong tap must not last 30 days. `INVITED` and `DECLINED` rows end 30 days after `created_at`.
- G3. An invitation needs a friendship. `Pair::separate` therefore also deletes `INVITED` and `DECLINED` rows of either person in the other's groups. A person who has joined stays when the friendship ends; the app says so.
- G4. `remove_member(tx, group, person)` is the only way out of a group. It deletes the row, sets the person's posts for this group from `SELECTED_GROUP` to `ONLY_ME` and raises their `privacy_revision` (so that a late wider choice is refused), deletes the numbers and answers of the person in this group, and deletes the challenges and events that they created there.
- G5. `delete_group(tx, group)` does the post part of G4 for everyone, deletes the row, and adds the job `ERASE_GROUP`. This job does nothing and exists for the deletion log, like `ERASE_COMMENT`. `parse` and `reapply` learn the kind `GROUP`.
- G6. `PUT /blocks/{userId}` also: `remove_member` for each in the other's groups, and deletes the numbers and answers of each in challenges and events that the other created. Otherwise a person could no longer reach their own number to take it back.
- G7. Handing over changes `owner_id`. Members in a block with the new owner are then removed with G4, and all rows with `INVITED` or `DECLINED` are deleted, because they came from the friend list of the earlier owner. If only `INVITED` went, the rest would show who declined. The new owner is not asked first: they get `GROUP_OWNER`, and the group tells them how to pass it on or delete it. If they already own 5 groups the answer is 409 `userId`/`cannotOwn`, which does not say why.
- G8. `mark_deleted` calls, in the same transaction, `delete_group` for each owned group and `remove_member` for the others. Accepted at once, and also after `reapply-deletions`.
- G9. `remove_content` also deletes the person's challenges, events, numbers and answers, with the same `until` on `created_at`, `shared_at` and `answered_at`. Groups and memberships stay.
- G10. Lists and counts of people leave out those in a block with the viewer and those being deleted. The members of `GroupDetail` are read with the columns `CARD` and `RELATION` of `people.rs`, so a relationship is described in one place. Order: `lower(display_name)`, then ID.
- G11. `GroupDetail` holds challenges that ended at most 30 days ago, newest `start_date` first, and events that began at most 30 days ago, by time.

### Challenges (`crates/domain/src/challenge.rs`)

- N1. Targets: 1 to 200 workouts, 10 to 20,000 minutes, 1,000 to 2,000,000 metres, else `target`/`outOfRange`. Largest shared value: 1,000, 150,000 and 10,000,000, else `value`/`outOfRange`.
- N2. Dates: 1 to 92 days, else `endDate`/`outOfRange`. The start is from today to 60 days ahead, else `startDate`/`outOfRange`. The API allows one day more on both sides, because it does not know the zone.
- N3. Sharing is open from the start date to 3 days after the end date. The phone uses its local date. The API accepts from 14 hours before the start date to 4 days and 12 hours after the end date begins, both in UTC, which contains the open days of every zone. Otherwise 409 `challenge`/`closed`. Taking back is always possible.
- N4. The value is counted on the phone from sessions with `status = 'COMPLETED'`, `source <> 'HEALTH_CONNECT'`, `local_date` within both dates, and no `superseded_by`. Phase 3 never lets an imported session replace a recorded one. `WORKOUTS`: their number. `ACTIVE_MINUTES`: whole minutes of the sum. `RUN_DISTANCE`: whole metres of the sum of known distances of `RUNNING`. `left_out_imported` counts completed sessions with `source = 'HEALTH_CONNECT'` in the same days without `superseded_by`, for `RUN_DISTANCE` only `RUNNING`. An imported copy of a recorded run is therefore not named as left out.
- N5. `challenge_preview` finds kind and dates in the saved copy of the group, and is `NOT_FOUND` without one. `challenge_share` counts again. If the value differs from the one in the request, nothing is sent and the answer is `CONFLICT` `value`/`changed`. So the interface can neither invent a number nor send another one than was shown.
- N6. A person has one number for each challenge. Sharing again replaces it and `shared_at`. Challenges are deleted with all numbers 30 days after the end date.

### Events

- E1. A new or changed time must be in the future (5 minutes tolerance) and at most 365 days ahead, else 422 `startsAt`/`outOfRange`. An event that has begun cannot be changed: 409 `event`/`past`.
- E2. Changing keeps all answers. A new time or place sends `EVENT_CHANGED`. Events are deleted with all answers 30 days after they began.
- E3. The time is one moment, shown in the zone of each phone. There is no repetition and no limit of places.
- E4. The place is plain text. It is not looked up and opens no map.

### Notifications (`services/api/src/notifications.rs`)

`notify(tx, kind, actor, target, recipients)` runs in the transaction of the change, in one statement for all recipients:

```sql
INSERT INTO notifications (recipient_id, actor_id, kind, target_id)
SELECT r, $1, $2, $3 FROM unnest($4::uuid[]) r WHERE r <> $1 AND NOT is_blocked(r, $1)
ON CONFLICT (recipient_id, kind, actor_id, target_id) DO UPDATE SET created_at = now()
```

| Kind | When | To | Target |
|---|---|---|---|
| `FRIEND_REQUEST` | A new `PENDING` row in `ask`, never for a declined one | The person asked | Actor |
| `FRIEND_ACCEPTED` | `befriend` | The other person | Actor |
| `POST_COMMENT`, `POST_REACTION` | A new comment; a first reaction, not a changed one | The post's author | Post |
| `GROUP_INVITE` | A new `INVITED` row, never for a declined one | The person invited | Group |
| `GROUP_JOINED` | Accepting | The owner | Group |
| `GROUP_OWNER` | Handing over | The new owner | Group |
| `GROUP_POST` | A new post for a group | The other members | Group |
| `CHALLENGE_NEW`, `EVENT_NEW` | Creating | The other members | Challenge, event |
| `EVENT_CHANGED` | E2 | Who answered `GOING` or `MAYBE` | Event |
| `EVENT_CANCELLED` | An event that has not begun is deleted by a person, also when they leave (G4). Not by the operator, with its group, or when its creator deletes the account: the actor is gone then, and the event only disappears | The same | Group |

- V1. A row is shown and counted only if `can_view_notification` is true at that moment. Removed friends, blocks, deleted posts and declined invitations therefore vanish by themselves.
- V2. The row holds no text. `is_new` is `created_at > notifications_seen_at`. The mark is `GREATEST(seen, LEAST(until + 1 ms, now()))`.
- V3. Several posts of one person in one group are one row that moves to the top.
- V4. Rows end after 90 days.

### Reports

`GROUP` is about the name, and can be reported by members and by a person with an open invitation. `CHALLENGE` and `EVENT` are for those who see them. The responsible person is the owner or the creator; one's own is 409. `fitness-api reports` shows the name, or title, place and note. `resolve … remove` sets the name of a group to `NULL`, or deletes the challenge or event with its numbers and answers at once. The owner may give a new name afterwards. Posts and comments in groups are reported as before.

### Clearing up

`sweep` also deletes: `INVITED` and `DECLINED` rows older than 30 days; challenges with `end_date` more than 30 days ago; events that began more than 30 days ago; notifications older than 90 days.

After a backup is restored, people who left or were removed would be members again, and withdrawn numbers would return. The deletion log does not hold this, as with blocks. The protection proposed for D13 gets three more statements, to run before the API starts: delete all `group_members` who are not the owner, all `challenges` and `group_events` with their numbers and answers, and all `notifications`; and set the name of each group with a report closed as `ACTIONED` to `NULL`. Owners then invite again. **Known limit**: a group that was handed over after the backup belongs to the earlier owner again. If that owner's account is deleted from the log, the group goes too. `PRODUCTION_SERVER.md` names this.

## Who sees what

New viewers for `matrix.rs`, in a group owned by `GroupOwner`. The post, challenge and event were made by `Maker`, a member.

| Viewer | Group | Post, media, comments | Challenge, event | Maker's number and answer |
|---|---|---|---|---|
| Maker | Yes | Yes | Yes | Yes |
| GroupOwner, a friend of Maker | Yes | Yes | Yes | Yes |
| Member who is not a friend of Maker | Yes | Yes | Yes | Yes |
| Member in a block with Maker, either direction | Yes, without Maker | No | No | No |
| Invited, who is Maker's friend | Name, owner and count in `GET /groups` only | No | No | No |
| Declined, withdrawn, former member, removed member | No | No | No | No |
| Close friend of Maker outside the group | No | No | No | No |
| Unrelated, signed out, no profile, being deleted | No | No | No | No |

After Maker leaves, is removed or asks for deletion, or the group is deleted, only Maker sees the post, and nobody the rest. `matrix.rs` gets an entry for each new route with these viewers, and `FIELDS` gets the new field names: `name isOwner memberCount owner invitedAtMs groups invites members invited challenges events title target startDate endDate numbers value sharedAtMs creator canChange place note startsAtMs answers answer actor targetId group isNew`. `leaks` allows a missing `visibility` for the author when `group` is given.

## Installed apps

The API is updated first. The app of Phase 1 keeps working without an update:

| What it meets | What happens |
|---|---|
| The new field `group` in a post | Ignored, because its answers allow unknown fields |
| Its own group post, made on a newer phone | `visibility` is missing, which it already shows as "Who can see this post is not confirmed" |
| Choosing "Only me" for such a post | Works. Another audience is refused with 422, and nothing changes |
| Comments of members who are not friends | Shown as usual. Their profile opens without details |
| Notifications | Written, not shown |

No request body or existing answer value changes. A test in `services/api/tests/groups.rs` holds a copy of the `Post` type from before Phase 6 and reads every answer with posts with it. The word `SELECTED_GROUP` must appear in no answer.

## Joins with Phase 5

| Part of Phase 5 | Addition |
|---|---|
| `GET /me/export` | New part `ExportPart::Groups`, for `Member` as the others. One row for each group, challenge, shared number, event and answer of the person. `value`: `OWNER`, `MEMBER`, `CHALLENGE`, `NUMBER WORKOUTS 4` (with the kind), `EVENT`, `ANSWER GOING`. `text`: only words that the person wrote: the name of an own group, the title of an own challenge, title, place and note of an own event, joined by line breaks. `post_id` is null. Open invitations are left out. The cursor is time and ID (of the group, challenge or event) and the value |
| The saved file | `social/groups.json` with these rows; `posts.json` names the group of a post. Nothing social is read back, so `formatVersion` stays 1. An API without this part answers 400; the phone then says that the social part failed, as for every other error |
| `FIELD_ERRORS` | Every pair of this page is added, sorted, with its text |
| Deleting local fitness records (X13) | `own_posts` and `widget_settings` are named as kept: the first is a copy of posts, the second a setting |
| After `data_import_apply` and `data_delete_local` | The shell also calls `widget_refresh` |
| `erase-account` | Uses the same function as the app, so G8 works |
| `DataScreen` | The row for the server also names groups, challenges and events |
| Pages and privacy text | `delete-account.html` gets the sentence "Groups that you own are deleted for everyone." The draft privacy text names groups, shared numbers and events, and how long they are kept |
| Statements that Phase 6 makes false | Changed in the same commit as the code, in both languages, and a condition before this API or app is released: `play-declarations.md` ("No workout and no measurement", the store text "Your fitness and health data stays on your phone", and the Data safety form: fitness info is collected, optional, only challenge numbers that a person shares), `delete-account.html` ("Your workouts and health data are not on our server") and the policy draft ("We cannot see: workouts … distances"). Each now says: except a number that you share in a challenge |

## Phone core

Server commands are methods of `MobileCore` with the name of the command, in `groups.rs` (`group_*`, `challenge_*`, `event_*`) and `notifications.rs`. Those that count take the time: `challenge_preview(&self, now: &Now, request)`, `challenge_share(&self, now: &Now, request)`. Local ones are functions: `journey::journey_get(storage, now, request)`, `widget::settings(storage) -> WidgetSettings`, `widget::update(storage, settings)`, `widget::view(storage, now) -> Option<WidgetView>`. `Now` is the one of Phase 2.

- C1. Texts are checked with new functions in `domain/social.rs` before sending: `group_name` (`name`), `item_title` (`title`), `event_place` (`place`), `event_note` (`note`). The API calls the same ones.
- C2. IDs of new groups, challenges and events are kept as for comments: a map from the request to its ID, only while it is not known whether it arrived.
- C3. `name_group_audience` runs on every received post in `feed`, `posts_of`, `group_posts` and `ask_about_post`, before saving or settling. C18 then works unchanged for "Only me" and the group.
- C4. `PendingPost` gets `group: Option<GroupRef>` as its last field. The name comes from the saved copy `groups`, else it is null. `pending_uploads`: with `group_id`, `Row::visibility()` is `SELECTED_GROUP`. A refusal `groupId`/`notMember` fails the post for good, and the person can cancel it. Retrying keeps the media ID, because the picture is not at fault.
- C5. Saved copies are in `social_cache` under `groups` and `group <id>`, written by `copies.rs` with `confirmed_age_ms`. `delete_expired` deletes each after 7 days without confirmation (C16), also one's own groups, because they hold other people. Every answer `GroupDetail` replaces its copy.
- C6. Only a 404 from `GET /groups/{id}` means that the group is gone. After a 404 from any other command about a group, challenge or event the core asks for the group once: 404 there closes it, otherwise the fresh `GroupDetail` is saved and the error is `NOT_FOUND` `item`/`gone` ("This is not available any more."). A group that is gone, leaving and deleting remove its copy, the copy `groups` and all saved post pictures. `forget_person` removes all copies of groups.
- C7. Group posts have no saved page. Notifications are not saved.

### Journey (`crates/domain/src/journey.rs`, `mobile-core/src/journey.rs`)

- W1. Sessions as in Progress: `COMPLETED`, `superseded_by IS NULL`, imports included, ordered by (`local_date`, `started_at_ms`, `id`).
- W2. `milestones(&[Counted]) -> Vec<Milestone>`, each at the session that reached it:

| Kind | Values |
|---|---|
| `FIRST_WORKOUT` | 1 |
| `WORKOUTS_TOTAL` | 10, 25, 50, 100, then every 100 |
| `RUN_DISTANCE`, the first single run of at least | 5,000, 10,000, 21,097 and 42,195 m. One run can reach several; only the longest is shown |
| `RUN_DISTANCE_TOTAL` | 50, 100, 250, 500 and 1,000 km, then every 1,000 km, in metres |
| `WEEKS_IN_A_ROW`, the first time, counted as in Progress | 4, 8, 12, 26, 52 |

- W3. The totals of a month come from the function behind `PeriodTotals`, with `without_distance`, and the screen shows the same note as Progress. `journey_get` answers 6 months that have a workout or a photo, newest first. A bad `before` is `before`/`invalid`. Empty months are left out and not mentioned.
- W4. `journey_read_photos` reads `GET /users/{me}/posts?limit=50` page by page, at most 20 pages, and replaces all of `own_posts` in one transaction only when every page has arrived. More than 1,000 posts: the newest 1,000. The time goes to `social_cache` as `own-posts`. `forget_post` deletes the row of one post, and `forget_everything_seen`, which runs after "Delete all content", deletes all rows and the time.
- W5. Photos open through `http://media.localhost/post/…` as elsewhere. Offline, a picture that is not saved shows the usual sentence.

### Widget (`mobile-core/src/widget.rs`)

- D1. Nobody is signed in, or nothing is chosen: `None`. A choice belongs to the account and starts as off.
- D2. `week`: workouts and whole minutes of the current week as in Progress, and the target of the goal `WEEKLY_WORKOUTS` unless it is paused.
- D3. `plan`: the first workout with status `PLANNED` from now to 7 days ahead, by Phase 2's `plan_get`. The title is shown, because the person chose this line.

## Android

**JNI** `widgetRead(dir, zone)`, on a worker thread, with `core.account()` only, like `remindersRebuild`:

```json
{ "widget": { "week": { "workouts": 3, "minutes": 125, "goal": 4 }, "plan": { "next": { "title": "Leg day", "date": "2026-12-26", "localTime": "18:00" } } } }
```

`widget` is null for D1. `week` and `plan` are null when not chosen, `goal` and `next` when there is none.

| Plugin command | Request | Answer | Rust handle |
|---|---|---|---|
| `widgetState` | none | `{ canAdd, placed }` | `widget_state() -> WidgetState` |
| `widgetAdd` | none | none. `UNAVAILABLE` when `isRequestPinAppWidgetSupported` is false | `widget_add()` |
| `widgetRefresh` | none | none, at once. The reading follows on a worker thread, and only if a widget is placed | `widget_refresh()` |

**`FitnessWidget.kt`**, an `AppWidgetProvider`, `exported="false"`, with `res/layout/widget.xml` and `res/xml/widget_info.xml`:

- A1. 3 by 2 cells (`minWidth` 180 dp, `minHeight` 110 dp), can be resized. `updatePeriodMillis` is 3,600,000. No WorkManager, alarm or network.
- A2. `widgetCategory` is `home_screen`; in `res/xml-v36` it is `home_screen|not_keyguard`, so that newer phones do not offer it on the lock screen.
- A3. Lines: name of the app; week, with a bar when there is a goal; plan with weekday and date, never "today", because the text can be an hour old. With `null`: name and "Open the app". A tap anywhere opens the app.
- A4. An error shows the neutral version, never the last one.
- A5. The preview in the widget list uses the neutral text. Colors come from resources for light and dark. Text sizes are in `sp`; the lines cut with "…". The whole widget has one content description made from its lines.
- A6. Android logs only the error code.
- A7. `RescheduleReceiver` and `ReminderAnswerReceiver` refresh the widget after their own work, and `RecordingService` after a run is finished from its notification.

**Shell** (`social_commands.rs`, new `group_commands.rs`, `widget_commands.rs`): `widget_refresh` after `widget_update`, after the account opens or closes, after every command that Phase 2 lists for reminders, and after `activity_update`, `goal_save`, `goal_end`, `run_start`, `run_finish`, `run_discard`, `health_sync`, `health_disconnect` and `overlap_resolve`. A failure is logged and does not fail the command. `widget_add` maps `UNAVAILABLE` to `CAPABILITY_UNAVAILABLE` `widget`/`unavailable`.

| Text | English | Vietnamese |
|---|---|---|
| `widget_description` | Your week and next workout | Tuần này và buổi tập tới |
| `widget_open` | Open the app | Mở ứng dụng |
| `widget_week` (plural) | %1$d workouts this week · %2$d min | Tuần này %1$d buổi · %2$d phút |
| `widget_goal` | %1$d of %2$d | %1$d trên %2$d |
| `widget_plan` | %1$s, %2$s · %3$s | %1$s, %2$s · %3$s |
| `widget_no_plan` | Nothing planned | Chưa có lịch tập |

## Screens

New routes in `router.svelte.ts`:

| Route | Screen in `features/` | Content |
|---|---|---|
| `groups` | `groups/Groups.svelte` | Invitations with "Join" and "Decline", own groups, "New group" |
| `group {id}` | `groups/Group.svelte` | Events, challenges, members, "Share a photo here", posts |
| `group-edit {id}` | `groups/GroupEdit.svelte` | Name. `null` is new |
| `group-people {id}` | `groups/GroupPeople.svelte` | Members and invitations; for the owner inviting, removing and handing over |
| `challenge {groupId, id}`, `challenge-new {groupId}` | `groups/Challenge.svelte`, `ChallengeNew.svelte` | |
| `event {groupId, id}`, `event-edit {groupId, id}` | `groups/Event.svelte`, `EventEdit.svelte` | |
| `notifications` | `notifications/Notifications.svelte` | |
| `journey` | `journey/Journey.svelte` | |
| `widget` | `settings/WidgetScreen.svelte` | |
| `compose {group?}` | exists | `group` is a `GroupRef` |
| `plan-edit {…, time?, title?, remind?}` | from Phase 2 | Three new optional values that fill the form. An event gives a reminder of 60 minutes before |

**Ways in**: "Groups" as the first link of the Friends tab, with the number of invitations. A bell with the unread count in the header of the Feed. "Journey" on the Profile and beside Progress. "Home screen widget" in Settings.

**Every screen** has loading, empty, error with "Try again", and content. The saved copy shows `SavedNote`, and buttons that need the server are replaced by "This needs a connection." Forms keep the typed text. Deleting, leaving, removing and handing over ask first. `lib/groups.svelte.ts` holds the last `GroupDetail` of each group and takes every answer of a command, so all open screens agree. A group that is gone (C6) closes its screens with "This group is not available any more."

| Screen | States and rules |
|---|---|
| Groups | Before "Join": owner, number of people, and the text `group.join.text`. After it the group opens |
| Group | Up to 3 coming events and open challenges, then "Show all". Menu: rename, delete (owner); leave (member); report (not one's own). Posts with `Pager` and `PostList` as in the feed, never offline. Name `null`: "Group without a name" |
| GroupPeople | Rows of `PersonRow`. The owner sees "Invited" and a list of friends who are not in the group. The menu of a member has "Remove" and "Make owner" |
| ChallengeNew | Title, kind, target, first and last day. Target in workouts, minutes or kilometres; the page turns kilometres into metres. Text `challenge.fixed` |
| Challenge | Title, kind, days, target, then people **by name** with number, a bar up to the target, and the day it was shared. No place, medal or word about being ahead. Below: "Your number" |
| Your number | Before the start: "Sharing opens on {date}." Open: the preview with exactly the row that others will see, then who sees it, then "Share this number". Already shared: the shared number, "Share the new number" when it differs, and "Take back". `value`/`changed` shows the new preview. Closed: only "Take back" |
| Event | Time in this phone's zone, place, note, three answers as radio buttons with "Take back my answer", people for each answer. "Add to my plan" while it has not begun. Answers are optional |
| EventEdit | Title, day, time, place, note. Text `event.seen` |
| Notifications | One line for each, new ones marked with a word and a dot. A tap opens the target; a request opens Friends, an invitation Groups. After the first page is shown, `notification_seen` is sent with the newest `createdAtMs` |
| Bell | Asks `notification_unread` after sign-in and when the app comes to the front, at most once a minute. An error changes nothing. The label holds the number in words; above 98 it says "99+" |
| Compose | A fourth audience "One of my groups" when the person has a group, then the choice of the group with none chosen before. From a group, it is chosen already. Publishing without a group is not possible |
| EditPost | A group post offers "Only me" and the group. If `group` is null, only "Only me" |
| Journey | Months with totals, milestones as sentences, and photos three in a row. A photo opens the post, a milestone the record. No comparison of pictures or months. `journey_read_photos` runs when the screen opens; offline: "Photos as of {time}" |
| WidgetScreen | Two switches, both off at first, each with an example; `widget.seen`; "Add to home screen" when `canAdd`, otherwise how to do it by hand |
| Person | After removing a friend: "You may still be in the same groups." Before blocking: `block.groups` |
| DeleteData, account | The names of one's own groups: "These groups are deleted for everyone", with "Hand over" to each. Offline or after an error the sentence stands without names |
| ReportForm | Texts for `GROUP`, `CHALLENGE` and `EVENT` |

### Texts

Files: new `lib/i18n/groups.ts` (groups, challenges, events, notifications) and `journey.ts` (journey, widget); `posts.ts`, `friends.ts`, `settings.ts` and `fields.ts` for the rest. The remaining labels follow the words on this page.

| Key | English | Vietnamese |
|---|---|---|
| `groups.title` | Groups | Nhóm |
| `groups.empty` | You are not in a group yet. | Bạn chưa ở nhóm nào. |
| `group.new` | New group | Tạo nhóm |
| `group.join`, `group.decline` | Join; Decline | Vào nhóm; Từ chối |
| `group.join.text` | People in this group will see your name, picture, username and what you share here. Some may not be your friends. | Người trong nhóm sẽ thấy tên, ảnh, tên người dùng và những gì bạn chia sẻ ở đây. Có thể có người chưa phải bạn bè của bạn. |
| `group.noName` | Group without a name | Nhóm chưa có tên |
| `group.invite` | Invite a friend | Mời bạn bè |
| `group.invited` | Invited | Đã mời |
| `group.leave` | Leave group | Rời nhóm |
| `group.leave.text` | Your photos here become visible only to you. Challenges and events you made, your numbers and your answers are deleted. | Ảnh của bạn trong nhóm sẽ chỉ mình bạn xem được. Thử thách và sự kiện bạn tạo, con số và câu trả lời của bạn sẽ bị xóa. |
| `group.remove` | Remove from group | Xóa khỏi nhóm |
| `group.handOver` | Make owner | Chuyển quyền chủ nhóm |
| `group.handOver.text` | {name} can then invite and remove people. You stay a member. | {name} sẽ có quyền mời và xóa người. Bạn vẫn ở trong nhóm. |
| `group.delete.text` | The group ends for everyone. Each person keeps their own photos, visible only to them. This cannot be undone. | Nhóm sẽ bị xóa với tất cả mọi người. Mỗi người giữ ảnh của mình, chỉ mình họ xem được. Không thể hoàn tác. |
| `group.gone` | This group is not available any more. | Nhóm này không còn nữa. |
| `group.share` | Share a photo here | Chia sẻ ảnh vào nhóm |
| `app.needsConnection` | This needs a connection. | Cần có kết nối mạng. |
| `audience.SELECTED_GROUP` | One of my groups | Một nhóm của tôi |
| `compose.audience.SELECTED_GROUP` | Everyone in "{group}" will see this post, also people who join later. | Mọi người trong "{group}" xem được bài này, cả người vào sau. |
| `post.audience.SELECTED_GROUP` | Visible to the group "{group}" | Nhóm "{group}" xem được |
| `block.groups` | You leave groups that this person owns, and this person leaves yours. In other groups you no longer see each other. | Bạn sẽ rời nhóm của người này, và người này rời nhóm của bạn. Ở nhóm khác, hai người không còn thấy nhau. |
| `challenge.new` | New challenge | Tạo thử thách |
| `challenge.WORKOUTS`, `ACTIVE_MINUTES`, `RUN_DISTANCE` | Workouts; Active minutes; Running distance | Số buổi tập; Số phút tập; Quãng đường chạy |
| `challenge.fixed` | This cannot be changed later. You can delete it and make a new one. | Sau này không sửa được. Bạn có thể xóa và tạo lại. |
| `challenge.yours` | Your number | Con số của bạn |
| `challenge.preview` | The group will see only this: | Nhóm sẽ chỉ thấy: |
| `challenge.seen` | Everyone in "{group}" can see it, also people who join later. It is deleted 30 days after the challenge ends. | Mọi người trong "{group}" xem được, cả người vào sau. Con số bị xóa 30 ngày sau khi thử thách kết thúc. |
| `challenge.manual` | It changes only when you share again. You never have to share. | Con số chỉ đổi khi bạn chia sẻ lại. Bạn không bắt buộc phải chia sẻ. |
| `challenge.imported` | {count} workouts from Health Connect are not counted. They stay on this phone. | {count} buổi từ Health Connect không được tính. Chúng chỉ nằm trên điện thoại này. |
| `challenge.share` | Share this number | Chia sẻ con số này |
| `challenge.takeBack` | Take back | Thu hồi |
| `challenge.none` | Nobody has shared a number. | Chưa ai chia sẻ con số. |
| `event.new` | New event | Tạo sự kiện |
| `event.GOING`, `MAYBE`, `NOT_GOING` | Going; Maybe; Not going | Sẽ đến; Có thể; Không đến |
| `event.seen` | Everyone in the group sees the time, place and answers. | Mọi người trong nhóm thấy thời gian, địa điểm và câu trả lời. |
| `event.plan` | Add to my plan | Thêm vào lịch tập |
| `event.plan.note` | If the event changes, change your plan yourself. | Nếu sự kiện thay đổi, bạn cần tự sửa lịch tập. |
| `notifications.title` | Notifications | Thông báo |
| `notifications.empty` | Nothing new. | Chưa có gì mới. |
| `notifications.none` | The app shows these only when you open it. | Ứng dụng chỉ hiện thông báo này khi bạn mở. |
| `notification.FRIEND_REQUEST` | {name} wants to be your friend | {name} muốn kết bạn với bạn |
| `notification.FRIEND_ACCEPTED` | {name} is now your friend | {name} đã là bạn của bạn |
| `notification.POST_COMMENT` | {name} commented on your post | {name} đã bình luận bài của bạn |
| `notification.POST_REACTION` | {name} reacted to your post | {name} đã bày tỏ cảm xúc về bài của bạn |
| `notification.GROUP_INVITE` | {name} invites you to "{group}" | {name} mời bạn vào "{group}" |
| `notification.GROUP_JOINED` | {name} joined "{group}" | {name} đã vào "{group}" |
| `notification.GROUP_OWNER` | {name} made you the owner of "{group}" | {name} đã chuyển "{group}" cho bạn |
| `notification.GROUP_POST` | {name} shared a photo in "{group}" | {name} đã chia sẻ ảnh trong "{group}" |
| `notification.CHALLENGE_NEW` | {name} made the challenge "{title}" | {name} đã tạo thử thách "{title}" |
| `notification.EVENT_NEW` | {name} made the event "{title}" | {name} đã tạo sự kiện "{title}" |
| `notification.EVENT_CHANGED` | Time or place of "{title}" has changed | "{title}" đã đổi giờ hoặc địa điểm |
| `notification.EVENT_CANCELLED` | An event in "{group}" was cancelled | Một sự kiện trong "{group}" đã bị hủy |
| `journey.title` | Journey | Hành trình |
| `journey.private` | Only you see this page. | Chỉ mình bạn thấy trang này. |
| `journey.empty` | Your first workout or photo will appear here. | Buổi tập hoặc ảnh đầu tiên sẽ hiện ở đây. |
| `milestone.FIRST_WORKOUT` | First workout | Buổi tập đầu tiên |
| `milestone.WORKOUTS_TOTAL` | {count} workouts so far | Đã tập {count} buổi |
| `milestone.RUN_DISTANCE` | First run of {km} km | Lần đầu chạy {km} km |
| `milestone.RUN_DISTANCE_TOTAL` | {km} km of running in total | Tổng cộng đã chạy {km} km |
| `milestone.WEEKS_IN_A_ROW` | {count} weeks in a row with a workout | {count} tuần liên tiếp có tập |
| `widget.title` | Home screen widget | Tiện ích màn hình chính |
| `widget.week` | Show this week | Hiện tuần này |
| `widget.plan` | Show the next workout | Hiện buổi tập tới |
| `widget.seen` | Anyone who looks at your home screen can read this. It can be up to an hour old, or older while the phone saves battery. | Ai nhìn màn hình chính của bạn cũng đọc được. Nội dung có thể cũ tới một giờ, hoặc lâu hơn khi máy tiết kiệm pin. |
| `widget.add` | Add to home screen | Thêm vào màn hình chính |
| `widget.byHand` | Press and hold an empty place on the home screen, then choose Widgets. | Nhấn giữ chỗ trống trên màn hình chính, rồi chọn Tiện ích. |
| `field.group.limit` | One person can own at most 5 groups. | Một người chỉ làm chủ được tối đa 5 nhóm. |
| `field.groups.limit` | You can be in at most 20 groups. | Bạn chỉ ở được tối đa 20 nhóm. |
| `field.members.limit` | A group has room for 30 people, open invitations included. | Một nhóm có tối đa 30 người, tính cả lời mời. |
| `field.group.owner` | Hand over the group first, or delete it. | Hãy chuyển quyền chủ nhóm hoặc xóa nhóm trước. |
| `field.challenge.limit` | This group already has 5 open challenges. | Nhóm đã có 5 thử thách đang mở. |
| `field.challenge.closed` | Numbers cannot be shared at this time. | Lúc này không chia sẻ con số được. |
| `field.event.limit` | This group already has 20 coming events. | Nhóm đã có 20 sự kiện sắp tới. |
| `field.event.past` | This event has already begun. | Sự kiện này đã bắt đầu. |
| `field.value.changed` | Your records changed. Check the new number. | Dữ liệu tập đã thay đổi. Hãy kiểm tra con số mới. |
| `field.groupId.required` | Choose a group. | Hãy chọn nhóm. |
| `field.groupId.notMember` | You are not in this group any more. | Bạn không còn ở nhóm này. |
| `field.visibility.groupFixed` | This post was made for a group. It can only be for that group or for you. | Bài này được đăng cho một nhóm. Chỉ có thể để nhóm đó hoặc mình bạn xem. |
| `field.target.outOfRange` | Choose 1 to 200 workouts, 10 to 20,000 minutes or 1 to 2,000 km. | Chọn 1 đến 200 buổi, 10 đến 20.000 phút hoặc 1 đến 2.000 km. |
| `field.startsAt.outOfRange` | Choose a time from now to one year ahead. | Hãy chọn thời gian từ bây giờ đến một năm tới. |
| `field.widget.unavailable` | as `widget.byHand` | như `widget.byHand` |

`endDate.outOfRange` and `startDate.outOfRange` have texts for plans since Phase 2. `ChallengeNew` shows its own: "A challenge lasts 1 to 92 days." ("Thử thách kéo dài 1 đến 92 ngày.") and "Choose a day from today to 60 days ahead." ("Hãy chọn ngày từ hôm nay đến 60 ngày tới.").

## Files and owners

**First, one commit by the core worker**: `crates/contracts/**`, `bindings.ts` with `pnpm types`, both migrations, the text functions in `domain/social.rs`, `domain/challenge.rs`, and the smallest changes that keep everything compiling (four audiences in each `match`). It also adds `ExportPart::Groups` and the pairs in `errors.rs`, and the commands to the shell answering `CAPABILITY_UNAVAILABLE`. Then four workers build at once:

| Worker | Files |
|---|---|
| Server | `services/api/**`: new `src/{groups,challenges,events,notifications}.rs`, `tests/{groups,challenges,events,notifications}.rs`; changes in `posts`, `interactions`, `people`, `account`, `jobs`, `reports`, `limits`, `shared`, `lib` and the existing tests |
| Core | `crates/domain/**`, `crates/mobile-core/**` |
| Android | `plugins/android-platform/**`, `apps/mobile/src-tauri/**` |
| Screens | `apps/mobile/src/**` except `bindings.ts` |
| At the end | `docs/**`, the draft terms and privacy text, `specs/015-*` to `019-*/validation.md` |

`domain/challenge.rs`, which server and core both call:

```rust
pub enum ChallengeKind { Workouts, ActiveMinutes, RunDistance }
impl ChallengeKind { pub fn check_target(self, target: u32) -> Checked<()>; pub fn check_value(self, value: u32) -> Checked<()>; }
/// `slack_days`: 0 on the phone, 1 on the server.
pub fn check_dates(start: Date, end: Date, today: Date, slack_days: i8) -> Checked<()>;
pub fn is_open_on(start: Date, end: Date, today: Date) -> bool;          // phone
pub fn may_be_open_at(start: Date, end: Date, now: Timestamp) -> bool;   // server
```

## Acceptance for the phase

With three accounts on emulators and the local services, An owns a group; Binh and Chi are An's friends and not each other's.

1. An makes a group and invites both. Binh joins, Chi declines. An still sees Chi as invited, and Chi is not told again.
2. Chi accepts a later invitation after 30 days (time set in the database). Binh shares a photo to the group. An and Chi see it there and not in their feeds. A fourth account that is Binh's close friend gets 404.
3. An makes a challenge. Binh sees the preview, shares 3 workouts, records another and still shows 3 until sharing again. The request on the wire holds one number and nothing else.
4. An makes an event. Binh answers "Going" and adds it to the plan. In airplane mode Binh can still read the event, and the reminder arrives.
5. Chi blocks Binh. Neither sees the other's photo, number or answer. An sees both.
6. An deletes the account after reading that the group ends. Binh's photo is visible only to Binh.
7. The Phase 1 app shows feed, profile and friends for all these accounts without an error.
8. The widget shows only the name of the app until Binh turns on a line, and again after signing out.

Each specification has its own scenarios. An emulator result is not proof for a phone.

## Only the owner can do

- **Decide whether the widget may show the newest photo of a friend.** Recommended: no (J15). A yes needs a rule for how old it may be and a sentence for the people whose photos are shown.
- **Decide whether numbers may include workouts from a watch.** Recommended: no (J10). Someone who records only with a watch has 0 to share. A yes changes the promise in the privacy model and needs a check of Google's Health Connect policy and legal review.
- Provide a Firebase project if notifications should arrive while the app is closed.
- Name who reads reports about groups, challenges and events (D10), and decide D13 with the three added statements.
- Deploy the API with migration 0005 before anyone gets the new app.
- Try the widget on the OPPO phone, and a group with at least three real people. Have the Vietnamese texts read by someone who speaks it.
- The draft terms do not mention groups. Have the added sentences checked with the rest of the legal text (P15).

## Known limits

- A group post, like any post, cannot be recalled from a screenshot or a saved copy.
- Members of a group see each other's names, also after a friendship ends. Someone in a block can guess that the other is in the group, because others may mention them.
- A shared number is not verified. The app cannot prove that a workout happened.
- Texts of challenges and events that the operator removes are gone at once and cannot be looked at again.
- Deleting an account or leaving deletes events that others may have planned. They get a notification only for events, only inside the app.
- With several rows of the same kind, only the newest time is kept, so there is no complete history of notifications.
- The activity summary in a post (E12, F04) is not part of Phases 2 to 4 or of this phase.
