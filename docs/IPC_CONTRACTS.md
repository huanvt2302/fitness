# Tauri IPC Contracts

Status: proposed. `crates/contracts` becomes the source of truth once it exists, and TypeScript types are generated from it.

## Conventions

- Commands are named `area_action` and take one request object.
- Fields are camelCase in JSON. IDs are UUID strings. Times are ISO 8601 with offset. Durations are integer milliseconds, distances are metres and weights are grams.
- A value that is not available is `null`. It is never `0`.
- Lists use `{ items, nextCursor }`.
- CI regenerates the TypeScript types and fails if the result differs from the committed file.

```rust
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IpcError {
    pub code: ErrorCode,
    pub message_key: String,          // translation key, not display text
    pub retryable: bool,
    pub fields: Vec<FieldError>,      // for forms
}
```

```ts
export async function call<K extends keyof Commands>(
  name: K, request: Commands[K]["request"],
): Promise<Commands[K]["response"]>;   // throws IpcError
```

## Error codes

| Code | Meaning | Retry |
|---|---|---|
| `VALIDATION` | A field is invalid | No |
| `UNAUTHENTICATED` | Sign-in needed | No |
| `NOT_FOUND` | Missing or not permitted | No |
| `CONFLICT` | State changed or duplicate | No |
| `OFFLINE` | No connection | Yes |
| `RATE_LIMITED` | Too many requests | Yes |
| `PERMISSION_DENIED` | Android permission missing | No |
| `CAPABILITY_UNAVAILABLE` | Not supported on this phone | No |
| `STORAGE` | Local database or file failure | Yes |
| `INTERNAL` | Unexpected; includes a reference ID for logs | Yes |

## Commands

| Command | Request | Response | Phase |
|---|---|---|---|
| `app_status` | none | `{ appVersion, schemaVersion, session }` | 0 |
| `auth_sign_up`, `auth_sign_in` | email, password | `SessionState` | 1 |
| `auth_verify_email`, `auth_reset_password` | email, code, and new password for reset | `SessionState` | 1 |
| `auth_request_code` | email, purpose | none | 1 |
| `auth_sign_out` | none | none | 1 |
| `profile_get`, `profile_update` | user ID; changes | `Profile` | 1 |
| `friends_search`, `friends_list` | query or filter, cursor | `Page<UserCard>` | 1 |
| `friends_request`, `friends_respond`, `friends_cancel`, `friends_remove` | user ID, and accept or decline | `Relationship` | 1 |
| `friends_set_close`, `friends_set_blocked` | user ID, on or off | `Relationship` | 1 |
| `feed_list`, `post_get` | cursor; post ID | `Page<Post>`; `Post` | 1 |
| `media_pick`, `media_capture` | none | `{ draftMediaId, previewUrl }` | 1 |
| `post_publish` | `PostDraft` | `{ postId, uploadState }` | 1 |
| `post_update`, `post_delete`, `post_hide` | post ID, changes | `Post` or none | 1 |
| `comment_create`, `comment_delete`, `reaction_set` | IDs, body or kind | `Comment` or none | 1 |
| `report_create` | target, reason, details | none | 1 |
| `activity_create`, `activity_update`, `activity_delete` | activity fields | `Activity` | 2 |
| `activity_list`, `activity_get` | range, cursor; ID | `Page<Activity>`; `ActivityDetail` | 2 |
| `timer_start`, `timer_pause`, `timer_resume`, `timer_finish` | session ID | `ActiveSession` | 2 |
| `routine_*`, `gym_set_save`, `gym_set_delete` | routine or set fields | `Routine`, `GymSession` | 2 |
| `schedule_save`, `schedule_list`, `schedule_move`, `schedule_cancel` | schedule fields | `Schedule` | 2 |
| `goal_save`, `goal_pause`, `analytics_summary` | goal; period | `Goal`; `Summary` | 2 |
| `health_status`, `health_request_permissions` | data types | `HealthStatus` | 3 |
| `health_sync`, `health_disconnect` | none; keep records or not | `SyncResult` | 3 |
| `overlap_resolve` | session ID, merge or separate | `Activity` | 3 |
| `run_start`, `run_pause`, `run_resume`, `run_finish`, `run_recover` | session ID, recovery choice | `ActiveRun` | 4 |
| `settings_get`, `settings_update` | changes | `Settings` | 1 |
| `data_export`, `data_delete_local`, `account_delete` | scope, confirmation | `ExportFile` or none | 1 to 5 |

`previewUrl` uses an app-only address served by Rust. It works only inside this WebView and only for media the core already authorized.

## Updates from Rust to the UI

| Channel | Payload | Notes |
|---|---|---|
| `run_progress` | state, active ms, distance or null, pace or null, signal quality | At most once a second, only while subscribed |
| `upload_progress` | post ID, state, bytes sent, bytes total | |
| `sync_progress` | record type, imported, updated, removed | |
| `session_changed` | signed in or out | |

An update is only a hint to redraw. After the WebView reloads, the UI asks for the current state with a command, so a missed update causes no error.

## Rust to Kotlin

| Plugin command | Request | Response |
|---|---|---|
| `healthAvailability` | none | `AVAILABLE`, `UPDATE_REQUIRED` or `UNAVAILABLE`, with features |
| `healthRequestPermissions` | data types | granted types |
| `healthReadChanges` | types, token | records, deleted IDs, next token, `tokenExpired` |
| `healthReadRange`, `healthAggregateDay` | types, range | records; totals |
| `recordingStart`, `recordingPause`, `recordingResume`, `recordingStop` | session ID, sampling settings | service state |
| `alarmsReplace` | full list of alarm ID, time, neutral text | scheduled IDs |
| `secretStore`, `secretLoad`, `secretDelete` | name, bytes | bytes or none |
| `photoPick`, `photoCapture` | none | private file reference |

`alarmsReplace` sends the complete list each time. Obsolete reminders therefore cannot remain.

## Kotlin service to Rust (JNI)

```rust
// Runs on a worker thread. Returns a status code; a panic never crosses the boundary.
fn recorder_append(session_id: Uuid, batch: &[RawLocation]) -> RecorderStatus;
fn recorder_command(session_id: Uuid, command: RecorderCommand) -> RecorderStatus;
fn recorder_restore(database_path: &Path) -> Option<ActiveRun>;
```
