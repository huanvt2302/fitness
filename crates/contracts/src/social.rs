//! Accounts, people and private posts. The interface and the API use the same types where the data is the same.

use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use crate::ActivityKind;

macro_rules! dto {
    ($(#[$meta:meta])* $name:ident { $($(#[$fmeta:meta])* $field:ident: $ty:ty),* $(,)? }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
        #[serde(rename_all = "camelCase")]
        pub struct $name { $($(#[$fmeta])* pub $field: $ty),* }
    };
}
/// A request. Unknown fields are refused.
macro_rules! request {
    ($(#[$meta:meta])* $name:ident { $($(#[$fmeta:meta])* $field:ident: $ty:ty),* $(,)? }) => {
        $(#[$meta])*
        #[derive(Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
        #[serde(rename_all = "camelCase", deny_unknown_fields)]
        pub struct $name { $($(#[$fmeta])* pub $field: $ty),* }
        // Requests can hold codes and private text, so they never print their values.
        impl std::fmt::Debug for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(stringify!($name))
            }
        }
    };
}
macro_rules! choice {
    ($(#[$meta:meta])* $name:ident { $($(#[$vmeta:meta])* $variant:ident),+ $(,)? }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
        #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
        pub enum $name { $($(#[$vmeta])* $variant),+ }
    };
}

// Profiles

choice!(
    /// From the narrowest to the widest. `SELECTED_GROUP` arrives with groups (F18).
    PostVisibility { OnlyMe, CloseFriends, Friends }
);
impl PostVisibility {
    pub const ALL: [Self; 3] = [Self::OnlyMe, Self::CloseFriends, Self::Friends];

    /// Every audience holds the ones before it.
    #[must_use]
    pub fn is_wider_than(self, other: Self) -> bool {
        self as u8 > other as u8
    }
}
request!(
    /// The birth date is checked on the phone and is not sent to the server.
    CreateProfileRequest {
        username: String,
        display_name: String,
        /// `YYYY-MM-DD`
        birth_date: String,
        accepts_terms: bool,
    }
);
dto!(
    /// A person's own profile.
    MyProfile {
        id: Uuid,
        username: String,
        display_name: String,
        bio: Option<String>,
        preferred_activities: Vec<ActivityKind>,
        /// Changes with every new picture. `null` when there is none.
        avatar_version: Option<String>,
        searchable: bool,
        default_visibility: PostVisibility,
        /// Rises with every change of name, bio or activities, not with a new picture.
        words_revision: i32,
        /// Rises with every accepted request about `searchable` or `defaultVisibility`.
        privacy_revision: i32,
    }
);
dto!(
    OwnProfile {
        profile: MyProfile,
        /// Set when the phone is offline and shows the saved copy.
        saved_at_ms: Option<i64>,
        /// False while an own privacy choice may still be on its way, so that the values in `profile` can change.
        privacy_known: bool,
    }
);
request!(
    /// `null` or a missing field keeps the current value. An empty `bio` removes it. Everything is saved or
    /// nothing, except that a refused request still saves what makes something narrower.
    #[derive(Default)]
    UpdateProfileRequest {
        /// The one that the person saw. Needed for the three fields below. When it has changed, they are refused with
        /// `wordsRevision`/`outdated`.
        #[serde(default)]
        words_revision: Option<i32>,
        #[serde(default)]
        display_name: Option<String>,
        #[serde(default)]
        bio: Option<String>,
        #[serde(default)]
        preferred_activities: Option<Vec<ActivityKind>>,
        /// The one that the person saw. Needed to be found in search or to widen the audience, otherwise refused with
        /// `privacyRevision`/`outdated`. Anything narrower is always accepted.
        #[serde(default)]
        privacy_revision: Option<i32>,
        #[serde(default)]
        searchable: Option<bool>,
        #[serde(default)]
        default_visibility: Option<PostVisibility>,
    }
);
request!(
    /// `null` removes the picture.
    SetAvatarRequest { draft_id: Option<Uuid> }
);
dto!(UserCard { id: Uuid, username: String, display_name: String, avatar_version: Option<String> });
choice!(
    /// How the signed-in person relates to someone. A declined request still reads `REQUEST_SENT` to its sender.
    RelationshipKind { Myself, None, RequestSent, RequestReceived, Friend, Blocked }
);
dto!(Relationship {
    kind: RelationshipKind,
    /// The signed-in person put them on their close-friends list. The other person never learns this.
    is_close_friend: bool,
});
dto!(Person { user: UserCard, relationship: Relationship });
dto!(
    /// `bio` and `preferredActivities` are given only to friends and to the person themselves.
    UserProfile {
        user: UserCard,
        relationship: Relationship,
        bio: Option<String>,
        preferred_activities: Vec<ActivityKind>,
    }
);

// Friends

request!(UserRequest { user_id: Uuid });
request!(UserPageRequest { user_id: Uuid, cursor: Option<String> });
request!(SearchRequest { query: String });
choice!(PeopleFilter { Friends, CloseFriends, Received, Sent, Blocked });
request!(PeopleRequest { filter: PeopleFilter, cursor: Option<String> });
request!(RespondRequest { user_id: Uuid, accept: bool });
request!(UserToggleRequest { user_id: Uuid, on: bool });
dto!(Invite { code: String, expires_at_ms: i64 });
request!(InviteCodeRequest { code: String });

// Posts

choice!(ReactionKind { Cheer, Strong, Fire, Heart });
dto!(ReactionCount { kind: ReactionKind, count: i64 });
dto!(PostMedia { media_id: Uuid, width: i32, height: i32 });
dto!(
    Post {
        id: Uuid,
        author: UserCard,
        caption: Option<String>,
        /// Only the author receives this. Others must not learn who is on the close-friends list. The phone also
        /// leaves it out for the author while an own choice may still be on its way.
        visibility: Option<PostVisibility>,
        /// Rises with every change of the caption. Only the author receives the revisions, because they tell of
        /// changes.
        words_revision: Option<i32>,
        /// Rises with every accepted request about `visibility`.
        privacy_revision: Option<i32>,
        media: Vec<PostMedia>,
        published_at_ms: i64,
        reactions: Vec<ReactionCount>,
        my_reaction: Option<ReactionKind>,
        comment_count: i64,
    }
);
request!(#[derive(Default)] PageRequest { cursor: Option<String> });
request!(PostRequest { post_id: Uuid });
request!(PostToggleRequest { post_id: Uuid, on: bool });
request!(
    /// Without `visibility` the post is visible only to its author.
    PublishRequest { draft_id: Uuid, caption: Option<String>, visibility: Option<PostVisibility> }
);
request!(
    /// `null` or a missing field keeps the current value. An empty caption removes it. The revisions work as in
    /// `UpdateProfileRequest`.
    UpdatePostRequest {
        post_id: Uuid,
        #[serde(default)]
        words_revision: Option<i32>,
        #[serde(default)]
        caption: Option<String>,
        #[serde(default)]
        privacy_revision: Option<i32>,
        #[serde(default)]
        visibility: Option<PostVisibility>,
    }
);
choice!(UploadState { Waiting, Uploading, Failed, Published });
dto!(
    /// A post on its way to the server.
    PendingPost {
        post_id: Uuid,
        caption: Option<String>,
        visibility: PostVisibility,
        state: UploadState,
        /// A translation key, when `state` is `FAILED`.
        error_key: Option<String>,
    }
);
dto!(
    Feed {
        items: Vec<Post>,
        next_cursor: Option<String>,
        /// Set when the phone is offline and shows the last saved page.
        saved_at_ms: Option<i64>,
    }
);
dto!(
    /// A picture chosen on the phone, already without its metadata.
    MediaDraft { draft_id: Uuid, width: i32, height: i32 }
);
request!(DraftRequest { draft_id: Uuid });
dto!(Comment { id: Uuid, author: UserCard, body: String, created_at_ms: i64, can_delete: bool });
request!(CommentPageRequest { post_id: Uuid, cursor: Option<String> });
request!(CreateCommentRequest { post_id: Uuid, body: String });
request!(CommentRequest { comment_id: Uuid });
request!(
    /// `null` removes the reaction.
    SetReactionRequest { post_id: Uuid, kind: Option<ReactionKind> }
);

// Reports

choice!(ReportTarget { User, Post, Comment });
choice!(ReportReason { Harassment, Sexual, Violence, SelfHarm, Spam, Privacy, Other });
request!(
    ReportRequest { target_kind: ReportTarget, target_id: Uuid, reason: ReportReason, details: Option<String> }
);

// Changes that the interface did not cause

choice!(
    /// Sent through the `app_watch` channel. Each is only a hint to ask for the current state again.
    AppEvent {
        SessionChanged,
        /// The session ended by itself, for example because it was closed on another phone.
        SessionEnded,
        // The app stopped unexpectedly last time.
        AppStopped,
        AccountDeleting,
        /// The server refused to delete the account. Nothing was deleted.
        DeletionRefused,
        PostsChanged,
        /// A reminder was answered outside of the interface.
        PlanChanged,
    }
);

// Settings of this phone

choice!(Language { System, En, Vi });
choice!(Theme { System, Light, Dark });
dto!(Settings { language: Language, theme: Theme });
