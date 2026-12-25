# Architecture

Status: proposed. Parts marked with a spike number (S1 to S8) are confirmed or replaced by the Phase 0 results. Decision records are in [decisions/](decisions/).

## Overview

```mermaid
graph TB
  subgraph Phone
    UI[Svelte 5 UI in WebView<br/>rendering, navigation, forms]
    CMD[Tauri commands<br/>validation, error mapping]
    APP[Rust application services]
    DOM[Rust domain and fitness rules]
    DB[(SQLite, one file per account)]
    KT[Kotlin plugin<br/>Health Connect, camera, picker, alarms, keystore]
    SVC[Recording foreground service<br/>location updates]
  end
  subgraph Server
    API[Rust Axum API]
    PG[(PostgreSQL)]
    OBJ[(Private object storage)]
    AUTH[Supabase Auth]
  end
  UI -- typed IPC --> CMD --> APP --> DOM
  APP --> DB
  APP -- plugin calls --> KT
  SVC -- JNI, sample batches --> APP
  APP -- HTTPS, user token --> API
  APP -- HTTPS --> AUTH
  API --> PG
  API --> OBJ
  API -- public signing keys --> AUTH
```

Dependencies point inward: UI to application to domain. Infrastructure implements interfaces that the domain or application defines. The domain has no knowledge of Tauri, SQL, HTTP or Android.

## Components

**Frontend (Svelte 5, TypeScript strict, Tailwind, Vite).** Plain Svelte with a small client-side router. SvelteKit is not needed because there is no server rendering. It holds only presentation state, and it never sees tokens, file paths or storage URLs.

**Rust core.** Loaded once in the app process. It has two entry points: Tauri commands from the UI, and JNI calls from the recording service. Both use the same application services, so the core must start without a Tauri window (S6).

**Kotlin plugin.** One plugin, `android-platform`, with a module per Android API. See [ANDROID_INTEGRATION.md](ANDROID_INTEGRATION.md).

**Backend (Axum).** One binary with the modules `identity`, `profiles`, `friends`, `posts`, `media`, `feed`, `interactions`, `reports`, `notifications` and `account`. A module calls another through its public service functions, not its tables. Background work (deleting stored files, clearing unused uploads, account deletion) runs inside the same binary from a PostgreSQL job table.

**External services.** Supabase Auth, PostgreSQL, private object storage, and Firebase Cloud Messaging in Phase 2. The API verifies tokens locally with the public keys Supabase publishes, which requires asymmetric signing keys on the project. The storage is reached through the S3 protocol, so the provider can change.

## Rules for state

| State | Owner | Others |
|---|---|---|
| Personal activity, plans, goals | SQLite through Rust | UI reads by command |
| Active recording | Recording service and Rust recorder | UI subscribes; closing the UI changes nothing |
| Social data | PostgreSQL through the API | Phone keeps a disposable cache |
| Session tokens | Rust, encrypted with an Android Keystore key | UI only knows signed in or signed out |
| Screen state | Svelte | Not persisted, except drafts through Rust |

Only Rust opens the database. All writes go through one connection, and reads use a small pool in WAL mode. Kotlin never opens the file, so there are no competing writers.

## Recording a run

1. The user taps Start. Rust creates the session row, then asks the plugin to start the service while the app is visible.
2. The service shows its notification, requests location updates and passes batches to Rust by JNI.
3. Rust filters each batch, appends it and updates totals in one transaction.
4. If the UI is open, Rust sends it a progress update. If not, recording continues.
5. Pause and finish go through Rust, whether they come from the UI or the notification.
6. After a crash, Rust finds an unfinished session at the next start and offers to resume, save or discard it. The missing time is stored as a gap.

Time is measured with the monotonic clock. Wall-clock changes do not affect duration. If JNI from the service proves unreliable in S6, the fallback is an append-only file written by Kotlin and imported by Rust.

## Domain model

Types belong to `crates/domain`; calculations to its `fitness` module.

| Area | Entities and value objects | Rules owned here |
|---|---|---|
| Identity | `UserId`, `Username`, `Profile`, `AdultConfirmation` | Username format, required confirmations |
| Social graph | `Friendship` (Pending, Accepted, Declined), `CloseFriendList`, `Block` | One relationship per pair, mutual friendship, block ends friendship |
| Content | `Post`, `Visibility`, `MediaItem`, `Comment`, `Reaction`, `SharedActivitySummary` | Default ONLY_ME, `can_view`, what a summary may contain |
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

Friendship: none to Pending (request), Pending to Accepted or Declined (recipient), Pending to none (requester cancels), Accepted to none (either removes). A block from any state deletes the friendship and prevents a new request in both directions.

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

There is no general two-way sync. Three separate mechanisms cover the product:

| Mechanism | Direction | Safety |
|---|---|---|
| Health Connect import | Android to SQLite | Upsert on external ID; cursor saved in the same transaction as the data |
| Post publishing | Phone to server | Client-generated ID and idempotency key; states stored in `pending_uploads` |
| Social cache | Server to phone | Read-only, short-lived, cleared at logout |

## Error handling

Every layer uses typed errors. The UI receives a stable code, a translation key and whether a retry makes sense. Codes are listed in [IPC_CONTRACTS.md](IPC_CONTRACTS.md). Logs contain codes and internal IDs, never health values, coordinates, captions or tokens.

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
