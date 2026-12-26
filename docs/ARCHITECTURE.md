# Architecture

Status: built. Each phase has a shared design in [specs/](../specs/), which takes precedence for its details. Parts marked with a spike number (S1 to S8) were confirmed or replaced by the Phase 0 results. Decision records are in [decisions/](decisions/).

## Overview

```mermaid
graph TB
  subgraph Phone
    UI[Svelte 5 UI in WebView<br/>rendering, navigation, forms]
    CMD[Tauri commands<br/>validation, error mapping]
    APP[Rust application services]
    DOM[Rust domain and fitness rules]
    DB[(SQLite, one file per account)]
    KT[Kotlin plugin<br/>Google sign-in, Health Connect, camera, picker, alarms, keystore]
    SVC[Recording foreground service<br/>location updates]
  end
  subgraph Server
    API[Rust Axum API]
    PG[(PostgreSQL)]
    OBJ[(Private object storage)]
    AUTH[Sign-in service<br/>self-run Supabase Auth]
  end
  GOOGLE[Google]
  UI -- typed IPC --> CMD --> APP --> DOM
  APP --> DB
  APP -- plugin calls --> KT
  SVC -- JNI, sample batches --> APP
  APP -- HTTPS, user token --> API
  APP -- HTTPS --> AUTH
  API --> PG
  API --> OBJ
  API -- public signing keys, account erasure --> AUTH
  KT -- identity token --> GOOGLE
  AUTH -- checks identity token --> GOOGLE
```

Dependencies point inward: UI to application to domain. Infrastructure implements interfaces that the domain or application defines. The domain has no knowledge of Tauri, SQL, HTTP or Android.

## Components

**Frontend (Svelte 5, TypeScript strict, Tailwind, Vite).** Plain Svelte with a small client-side router. SvelteKit is not needed because there is no server rendering. It holds only presentation state, and it never sees tokens, file paths or storage URLs.

**Rust core.** Loaded once in the app process. It has two entry points: Tauri commands from the UI, and JNI calls from the recording service. Both use the same application services, so the core must start without a Tauri window (S6).

**Kotlin plugin.** One plugin, `android-platform`, with a module per Android API. See [ANDROID_INTEGRATION.md](ANDROID_INTEGRATION.md).

**Backend (Axum).** One binary with the modules `auth` (token check), `people` (profiles, search, friends, blocks, invites), `media`, `posts` (posts, feed, hiding), `interactions` (comments, reactions), `reports`, `account` (deletions), `ai` (coach and its administration), `limits` and `jobs`. `notifications` arrives with F07. Who may see a post is decided only by the SQL function `can_view_post`. Background work (deleting stored files, clearing unused uploads and old requests, erasing content and accounts, writing the deletion log) runs inside the same binary from a PostgreSQL job table, every 30 seconds.

**External services.** Google for identity, a self-run copy of Supabase Auth for sessions, PostgreSQL, and private object storage. Optionally one AI service that an administrator chooses: Google, Anthropic, OpenAI or a compatible one. Only the API talks to it. Firebase Cloud Messaging is not used (D16). The phone gets an identity token from Google and exchanges it at the sign-in service. The API verifies the tokens of that service locally with its public keys, which requires asymmetric signing keys. The storage is reached through the S3 protocol, so the provider can change.

## Rules for state

| State | Owner | Others |
|---|---|---|
| Personal activity, plans, goals | SQLite through Rust | UI reads by command |
| Active recording | Recording service and Rust recorder | UI subscribes; closing the UI changes nothing |
| Social data | PostgreSQL through the API | Phone keeps a disposable cache |
| Posts waiting to be sent | SQLite through Rust, with picture files | UI reads by command |
| Which account is open | Rust, in the file `active-account` | Android services read it through Rust |
| Language and theme | Rust, in a settings file of the phone | Not tied to an account |
| Session | Rust. Refresh token encrypted with an Android Keystore key, access token in memory | UI only knows signed out, profile needed or signed in |
| Screen state | Svelte | Not persisted, except drafts through Rust |

Only Rust opens the database. All writes go through one connection, and reads use a small pool in WAL mode. Kotlin never opens the file, so there are no competing writers.

## Recording a run

1. The user taps Start. Rust creates the session row, then asks the plugin to start the service while the app is visible.
2. The service shows its notification, requests location updates and passes batches to Rust by JNI.
3. Rust filters each batch, appends it and updates totals in one transaction.
4. If the UI is open, Rust sends it a progress update. If not, recording continues.
5. Pause and finish go through Rust, whether they come from the UI or the notification.
6. After a crash, Rust finds an unfinished session at the next start and offers to resume, save or discard it. The missing time is stored as a gap.

Time is measured with the monotonic clock. Wall-clock changes do not affect duration. JNI from the service worked in S6 on an emulator, also without a window.

## Domain model

Types belong to `crates/domain`; calculations to its `fitness` module.

| Area | Entities and value objects | Rules owned here |
|---|---|---|
| Identity | Username, display name, bio, adult confirmation, terms version | Text limits, username format, age. In `social.rs`, called by phone and API |
| Social graph | Friendship (pending, accepted, declined), close friends, block, invite code | Code format in `social.rs`. One relationship per pair and its changes are rules of the API, inside database transactions |
| Content | Post, visibility, media, comment, reaction, report; activity summary later | Text limits in `social.rs`. Default ONLY_ME and `can_view_post` in the API and its database |
| Activity | `ActivitySession`, `ActivityType`, `ActiveDuration`, `Distance`, `HeartRate`, `DataSource` | Duration excludes pauses, missing is not zero, valid ranges |
| Gym | `Routine`, `Exercise`, `WorkoutExercise`, `WorkoutSet`, `Weight` | Set validation, progress, unit conversion |
| Running | `RunRecorder`, `RoutePoint`, `RouteSegment`, `Pace`, `Gap`, `SanitizedRoute` | Sample filtering, distance, pace, endpoint hiding |
| Import | `ImportedRecord`, `ExternalId`, `SyncCursor`, `OverlapDecision` | Idempotent import, overlap, deletion |
| Planning | `WorkoutSchedule`, `Recurrence`, `ScheduleException`, `Reminder`, `QuietHours` | Occurrences in local time, snooze, rest days |
| Goals | `Goal`, `GoalPeriod`, `GoalProgress` | Versioned goals, no penalty for rest or pause |

### State machines

```mermaid
stateDiagram-v2
  [*] --> Ready
  Ready --> Recording: start
  Recording --> Paused: pause
  Paused --> Recording: resume
  Recording --> Interrupted: process lost
  Paused --> Interrupted: process lost
  Interrupted --> Recording: user resumes, gap stored
  Interrupted --> Completed: user saves
  Interrupted --> Discarded: user discards
  Recording --> Completed: finish
  Paused --> Completed: finish
  Completed --> [*]
```

Friendship: none to Pending (request), Pending to Accepted or Declined (recipient), Pending to none (requester cancels), Accepted to none (either removes). A request to someone who has already asked, or an invite code, leads to Accepted at once. Declined still looks Pending to its sender, also after cancelling and asking again. Pending and Declined both end 30 days after the request was sent. A block from any state deletes the friendship and prevents a new request in both directions. Only when the sender of a declined request blocks does that request stay, so that blocking and unblocking cannot send it again.

### Key interfaces

```rust
pub trait ActivityRepository {
    async fn upsert(&self, session: &ActivitySession) -> Result<(), StoreError>;
    async fn in_range(&self, range: TimeRange) -> Result<Vec<ActivitySession>, StoreError>;
}
pub trait HealthSource {
    async fn changes(&self, cursor: Option<SyncCursor>) -> Result<ChangePage, HealthError>;
}
pub trait Clock { fn now(&self) -> OffsetDateTime; fn monotonic(&self) -> Duration; }
```

## Synchronization

There is no general two-way sync. Four separate mechanisms cover the product:

| Mechanism | Direction | Safety |
|---|---|---|
| Health Connect import | Android to SQLite | Upsert on external ID; cursor saved in the same transaction as the data |
| Post publishing | Phone to server | IDs chosen on the phone, so that a repeat returns the first result; states stored in `pending_uploads` |
| Social cache | Server to phone | First feed page and own profile, read-only, shown only while offline and marked with their time. Deleted at sign-out and when a session ends by itself |
| Saved pictures | Server to phone | Shown after the API confirms permission for the view, or while offline. Deleted on a 404. At most 100 MB |

## Error handling

Every layer uses typed errors. The UI receives a stable code, a translation key and whether a retry makes sense. Codes are listed in [IPC_CONTRACTS.md](IPC_CONTRACTS.md). 502, 503 and 504 without problem details count as offline. Logs contain codes, and on the server the route without the IDs in it, never health values, coordinates, captions, names, email addresses, links or tokens.

## Verified versions

Checked on 2026-12-25. Exact versions are locked during task T003.

| Component | Latest stable | Note |
|---|---|---|
| Tauri and its CLI | 2.13.1 | 3.0 is in alpha and is not used |
| SQLx | 0.9.1 | Needs Rust 1.94 or newer; has an SQLCipher option |
| Axum | 0.8.9 | |
| reqwest | 0.13.5 | |
| Health Connect client | 1.1.0 | 1.2.0 is in alpha |
| tauri-specta | 1.0.2 | The version for Tauri 2 is a release candidate |
| Spec Kit | 1.5.1 | |
