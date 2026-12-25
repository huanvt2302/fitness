//! Types used only between the mobile core and the API.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{ChallengeKind, ErrorCode, EventAnswer, FieldError, PostVisibility, ReactionKind};

/// RFC 9457 problem details, sent as `application/problem+json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Problem {
    pub title: String,
    pub status: u16,
    pub code: ErrorCode,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fields: Vec<FieldError>,
}

/// The phone chooses the ID, so that a repeated request cannot create a second upload.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CreateUploadRequest {
    pub id: Uuid,
    pub content_type: String,
    pub byte_size: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UploadLink {
    pub media_id: Uuid,
    /// Send the file with `PUT` and exactly these headers: content type and content length.
    pub url: String,
    pub expires_in_seconds: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaInfo {
    pub media_id: Uuid,
    pub width: i32,
    pub height: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaLink {
    pub url: String,
    pub expires_in_seconds: u64,
}

/// Creates the caller's profile. The phone has checked the age; the birth date itself stays there.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CreateProfileBody {
    pub username: String,
    pub display_name: String,
    pub adult_confirmed: bool,
    pub terms_version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MediaIdBody {
    pub media_id: Uuid,
}

/// The phone chooses the ID, so that a repeated request cannot create a second post.
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CreatePostBody {
    pub id: Uuid,
    pub media_ids: Vec<Uuid>,
    #[serde(default)]
    pub caption: Option<String>,
    #[serde(default)]
    pub visibility: Option<PostVisibility>,
    /// Left out without a value, for a server from before Phase 6.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group_id: Option<Uuid>,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UpdatePostBody {
    #[serde(default)]
    pub words_revision: Option<i32>,
    #[serde(default)]
    pub caption: Option<String>,
    #[serde(default)]
    pub privacy_revision: Option<i32>,
    #[serde(default)]
    pub visibility: Option<PostVisibility>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CreateCommentBody {
    pub id: Uuid,
    pub body: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReactionBody {
    pub kind: ReactionKind,
}

// Groups. The phone chooses the IDs.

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

/// `GET /me/export?part=`: what no other route gives a person about themselves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ExportPart {
    Comments,
    Reactions,
    HiddenPosts,
    Reports,
    Account,
    Groups,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportEntry {
    pub created_at_ms: i64,
    /// Null when there is none, or when the person cannot see that post any more.
    pub post_id: Option<Uuid>,
    /// The reaction, the reason of a report, the event for `ACCOUNT`, or what a row of `GROUPS` is about.
    pub value: Option<String>,
    /// The comment, the details of a report, or the words about a group, challenge or event.
    pub text: Option<String>,
}
