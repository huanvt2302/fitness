# Tauri IPC Contracts

Status: `crates/contracts` is the source of truth, and TypeScript types are generated from it. The commands of Phases 0 and 1 are listed in `crates/contracts/src/typescript.rs`, apart from `run_watch` and `app_watch`, which take a channel. Some commands of later phases already exist there for the Phase 0 test screens. The rest are proposals.

## Conventions

- Commands are named `area_action` and take one request object.
- Fields are camelCase in JSON. IDs are UUID strings. Times are milliseconds since 1970 in UTC, with the offset in minutes beside them where the local time matters. Durations are integer milliseconds, distances are metres and weights are grams.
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
| `UNAUTHENTICATED` | Sign-in needed, or needed again | No |
| `NOT_FOUND` | Missing or not permitted | No |
| `CONFLICT` | State changed or duplicate. A field can say which | No |
| `OFFLINE` | No connection, or the API is not reachable behind its proxy | Yes |
| `RATE_LIMITED` | Too many requests | Yes |
| `PERMISSION_DENIED` | Android permission missing | No |
| `CAPABILITY_UNAVAILABLE` | Not supported on this phone, or not configured | No |
| `STORAGE` | Local database or file failure | Yes |
| `INTERNAL` | Unexpected | Yes |

Fields that carry a meaning beyond a form:

| Code | Field and reason | Meaning |
|---|---|---|
| `CAPABILITY_UNAVAILABLE` | `google`/`unavailable` | No Google account or no Google Play services on the phone |
| `CAPABILITY_UNAVAILABLE` | `signIn`/`notConfigured` | This build has no addresses or no Google client ID |
| `CONFLICT` | `google`/`otherAccount` | Another Google account was chosen to confirm a deletion |
| `UNAUTHENTICATED` | `account`/`notDeleted` | The server refused the deletion. Nothing was deleted |
| `OFFLINE` | `account`/`maybeDeleted` | The answer to an account deletion is unknown. The phone keeps the records and asks again by itself |
| `OFFLINE` | `content`/`maybeDeleted` | The answer to "delete content" is unknown. Unsent posts stay held until the person sends or cancels them, and nothing is asked again by itself |
| `CONFLICT` | `run`/`unfinished` | Finish or discard the run first |
| `CONFLICT` | `account`/`deleting` | This account is being deleted |
| `CONFLICT` | `wordsRevision`/`outdated` | The words have changed since the person saw them. Of this change, only what makes the audience narrower was saved. Read it again and ask the person |
| `CONFLICT` | `privacyRevision`/`outdated` | The same for a choice of a wider audience. Both fields can come together |
| `CONFLICT` | `username`/`taken` | The username is in use |
| `CONFLICT` | `code`/`limit` | Too many open invite codes |
| `VALIDATION` | `acceptsTerms`/`required` | The terms were not accepted |
| `VALIDATION` | `file`/`tooLarge`, `file`/`notAnImage`, `file`/`notUploaded` | The server refused the picture |
| `VALIDATION` | `mediaIds`/`notReady` | The picture cannot be used for this post |

A post that was refused has a translation key in `PendingPost.errorKey`. For a broken rule it is `field.<field>.<reason>`, otherwise the general key of the error.

## Commands

| Command | Request | Response | Phase |
|---|---|---|---|
| `app_status` | none | `{ appVersion, schemaVersion, session }` | 0 |
| `auth_sign_in_google` | none | `SessionState`, or `null` when the person closed Google's sheet | 1 |
| `auth_sign_out` | none | none | 1 |
| `profile_create` | username, display name, birth date, terms accepted | `MyProfile` | 1 |
| `profile_me` | none | `OwnProfile`, with `savedAtMs` for a saved copy and `privacyKnown` | 1 |
| `profile_update`, `profile_set_avatar` | both revisions and changes; draft ID or `null` | `MyProfile` | 1 |
| `profile_get` | user ID | `UserProfile` | 1 |
| `friends_search` | query | `Person[]` | 1 |
| `friends_list` | filter, cursor | `Page<Person>` | 1 |
| `friends_request`, `friends_cancel`, `friends_remove` | user ID | `Relationship` | 1 |
| `friends_respond` | user ID, accept or not | `Relationship` | 1 |
| `friends_set_close`, `friends_set_blocked` | user ID, on or off | `Relationship` | 1 |
| `invite_create`, `invite_cancel_all` | none | `Invite`; none | 1 |
| `invite_accept` | code | `UserProfile` | 1 |
| `media_pick`, `media_capture` | none | `MediaDraft`, or `null` when nothing was chosen | 1 |
| `media_discard` | draft ID | none | 1 |
| `feed_list` | cursor | `Feed`, with `savedAtMs` for a saved page | 1 |
| `post_list` | user ID, cursor | `Page<Post>` | 1 |
| `post_get` | post ID | `Post` | 1 |
| `post_publish` | draft ID, caption, visibility | `PendingPost` | 1 |
| `post_pending` | none | `PendingPost[]` | 1 |
| `post_retry`, `post_cancel` | post ID | `PendingPost`; none | 1 |
| `post_update` | post ID, both revisions, changes | `Post` | 1 |
| `post_delete`, `post_set_hidden` | post ID; on or off | none | 1 |
| `comment_list` | post ID, cursor | `Page<Comment>` | 1 |
| `comment_create`, `comment_delete` | post ID and body; comment ID | `Comment`; none | 1 |
| `reaction_set` | post ID, kind or `null` | `Post` | 1 |
| `report_create` | target, reason, details | none | 1 |
| `settings_get`, `settings_update` | none; language and theme | `Settings`. A new theme also changes the signs of Android's status bar | 1 |
| `account_delete_content`, `account_delete` | none | `true`, or `false` when the person closed Google's sheet | 1 |
| `activity_create`, `activity_update`, `activity_delete` | activity fields | `Activity` | 2 |
| `activity_list`, `activity_get` | range, cursor; ID | `Page<Activity>`; `ActivityDetail` | 2 |
| `timer_start`, `timer_pause`, `timer_resume`, `timer_finish` | session ID | `ActiveSession` | 2 |
| `routine_*`, `gym_set_save`, `gym_set_delete` | routine or set fields | `Routine`, `GymSession` | 2 |
| `schedule_save`, `schedule_list`, `schedule_move`, `schedule_cancel` | schedule fields | `Schedule` | 2 |
| `goal_save`, `goal_pause`, `analytics_summary` | goal; period | `Goal`; `Summary` | 2 |
| `health_status`, `health_request_permissions` | data types | `HealthStatus` | 3 |
| `health_sync`, `health_disconnect` | none; keep records or not | `SyncResult` | 3 |
| `overlap_resolve` | session ID, merge or separate | `Activity` | 3 |
| `run_current` | none | `ActiveRun` or `null` | 4 |
| `run_start`, `run_pause`, `run_resume`, `run_finish`, `run_recover` | session ID, recovery choice | `ActiveRun` | 4 |
| `data_export`, `data_delete_local` | scope, confirmation | `ExportFile` or none | 5 |

`MyProfile` and one's own `Post` carry a `wordsRevision` and a `privacyRevision`. `profile_update` and `post_update` send back the ones that the person saw (C18 of the [shared design](../specs/phase-1-design.md#changes-made-while-building)). After an outdated or lost answer, Rust reads the current state and answers with success if everything is as asked. A narrower audience in a refused change is saved all the same. It never widens anything again by itself.

While a privacy choice is being sent, or may still take effect after a lost answer, the audience is not known. `profile_me` then has `privacyKnown: false`, and one's own `Post` has a `privacyRevision` but `visibility: null`. The interface shows no audience as certain, and a new post starts with "Only me". Rust keeps this knowledge, also after a restart, and settles it at the next read that reaches the server.

No command takes or returns a password, an emailed code or a token.

## Pictures

The interface shows pictures through an app-only address served by Rust:

| Address | Picture |
|---|---|
| `http://media.localhost/draft/{draftId}` | A draft or unsent post of the open account. The draft ID is the post ID |
| `http://media.localhost/post/{postId}/{mediaId}` | A post, after the API has confirmed permission for this view, or the saved copy while offline |
| `http://media.localhost/avatar/{userId}/{avatarVersion}` | A profile picture, in the same way |

Anything else, or anything not permitted, gives 404. A picture that is still loading after 25 seconds gives 503, and asking for the same address again waits for that download. The interface never receives a storage link or a file path.

## Updates from Rust to the UI

The interface opens a channel and passes it to a command as the argument `channel`. A later call replaces the earlier watcher. The functions `watchRun` and `watchApp` in `apps/mobile/src/lib/ipc/index.ts` do this.

| Command | Payload | Sent |
|---|---|---|
| `run_watch` | `ActiveRun`, or `null` without a run | The current state, then after every change |
| `app_watch` | `AppEvent` | When something changed without the interface |
| Proposed with F10 | Progress of an import | |

| `AppEvent` | Meaning | What the interface does |
|---|---|---|
| `SESSION_CHANGED` | Signed in or out | Asks `app_status` |
| `SESSION_ENDED` | The session ended by itself, for example because it was closed on another phone | Asks `app_status` and gives the reason |
| `ACCOUNT_DELETING` | The account is being deleted | The same |
| `DELETION_REFUSED` | The server refused an earlier account deletion. Nothing was deleted | The same |
| `POSTS_CHANGED` | The state of an unsent post changed | Asks `post_pending` |

The app calls `app_watch` before `app_status`, so that no change is missed between the two. A reason that no page has shown waits for the next page and is sent once. The other events are only hints to ask again, so a missed one causes no error.

## Rust to Kotlin

| Plugin command | Request | Response |
|---|---|---|
| `themeShow` | dark, light, or `null` to follow the phone | none |
| `healthState` | none | `AVAILABLE`, `UPDATE_REQUIRED` or `UNAVAILABLE`, and granted types |
| `healthRequestPermissions` | data types | granted types |
| `healthNewToken`, `healthChanges` | none; token | token; records, deleted IDs, next token, expired or not |
| `healthRange` | start, end, page | records, next page |
| `locationPermission`, `notificationPermission` | none | granted or not |
| `recordingStart`, `recordingRefresh` | run | none |
| `alarmsReplace` | full list of alarm ID and time | none |
| `secretStore`, `secretLoad`, `secretDelete` | name, text | text or none |
| `googleIdToken` | client ID, SHA-256 of the nonce in hex | identity token, or `null` when the sheet was closed |
| `googleClearState` | none | none |
| `photoPick`, `photoCapture` | none | private file, width, height, or `null` when nothing was chosen |
| `photosClear` | none | none |

`secretLoad` answers "none" only when the secret is missing or certainly lost, see [SECURITY_MODEL.md](SECURITY_MODEL.md#sign-in-and-sessions). A failure that may pass is an error, and the secret stays.

`alarmsReplace` sends the complete list each time. Obsolete reminders therefore cannot remain.

## Kotlin service to Rust (JNI)

```rust
// Kotlin calls these through CoreBridge, on a worker thread. Each takes the app's data folder and returns
// JSON: { "ok": … } or { "error": { "code": … } }. A panic becomes INTERNAL and never crosses the boundary.
recorderAppend(dir, sessionId, samples)      // saves GPS samples, returns the run
recorderCommand(dir, sessionId, command)     // PAUSE, RESUME or FINISH from the notification
recorderCurrent(dir)                         // the unfinished run, or null
remindersRebuild(dir, zone)                  // the complete list of alarms for this time zone
```
