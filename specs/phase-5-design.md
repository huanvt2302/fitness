# Phase 5: quality and beta, shared design

On 2026-12-25 the owner asked to build all remaining phases without stopping for questions. That is taken as approval to build Phase 5. The owner has not reviewed this text line by line and can change any decision later. The specification is in [014-beta-readiness](014-beta-readiness/spec.md). Where they differ, this file wins.

It completes F15: export, restore, deletion of local records and one screen for all data. It also covers accessibility, measurements, security, old Android versions, crashes, error texts, and the documents for Google Play. It adds no dependency, permission, account, cost or outside service.

**Expected from earlier phases.** Migrations 0004 to 0006 of the designs for [Phase 2](phase-2-design.md), [Phase 3](phase-3-design.md) and [Phase 4](phase-4-design.md) are in place. If their code names a file or function differently, keep its name and this design's behavior.

**What was checked.** The Rust types below compile together with those of Phase 2 in a copy of `crates/contracts`. The migration and the deletion ran in SQLite on top of migrations 0001 to 0006, with one row of every kind. The library versions were looked up in the OSV database. The column `restored`, added later, ran in the same way. `ExportReady.left_out` was added after the types were compiled. Nothing else here has been run.

## Decisions

| # | Decision | Reason |
|---|---|---|
| D8 | **No automatic backup. A person saves a file and can restore it.** The screen says when the last file was saved | Settles the open point without a server, a key or a cost. It protects only people who do it, so the screen says plainly what is lost otherwise |
| D9 | **The database stays unencrypted by the app.** The reason of Phase 2 was that a lost key destroys the only copy. A restore now exists, but most people will have no recent file | Look at it again only if files are saved regularly. A conversion would then need: save a file, convert into a new database, check, swap |
| B1 | One ZIP with open formats: JSON for everything, CSV for spreadsheets, GPX for routes. The same file is used to restore | One format to test. The person can read it without this app |
| B2 | Rust writes and reads plain files in a private folder. Kotlin only packs and unpacks them with Android's own `java.util.zip` | No new crate, and all rules stay in Rust |
| B3 | Android's save dialog offers **only places on the phone or connected to it** (`EXTRA_LOCAL_ONLY`) | The rule says that fitness data never leaves the phone unless a person shares a chosen summary. A cloud place in the dialog would send all of it. The person then copies the file to a computer or USB stick. One line changes this if the owner decides otherwise. Opening a file has no such limit, because nothing leaves the phone |
| B4 | The file is not encrypted | A password that is forgotten makes it worthless. The screen warns before saving |
| B5 | A restore adds what is missing. A record with the same ID on the phone always wins, with everything below it | Repeating is harmless, and nothing on the phone is overwritten |
| B6 | Social data is in the file but is never restored | It lives on the server. Uploading old posts again could show them to people who should not see them |
| B7 | Without a connection, the file is made without the social part, and the screen says so | Everything must work in airplane mode. The person can repeat it later |
| B8 | Only **own** content is exported. Comments by others under own posts are left out; their number is in the file | Their words belong to them |
| B9 | One additive API route, `GET /me/export`, for what no route gives a person about themselves. Older servers and older apps go on working | Smallest addition. Everything else is read through existing routes |
| B10 | "Delete all fitness records on this phone" is one action without parts. Imported data alone can already be deleted (Phase 3), and single records, plans and goals too | The privacy model asks for it. More switches would be more ways to delete the wrong thing |
| B11 | Crashes are written down on the phone only: time, version and place in the code. No message text, nothing is sent. The person can read, copy and delete it | No outside service. A message can hold what someone typed |
| B12 | Every pair of field and reason is in one list in Rust. Debug builds stop at an unknown pair, and a test demands a text in both languages | "100% of errors have a text" becomes checkable |
| B13 | Two public pages come from the API below `/api/v1/pages/`: deleting an account, and the privacy policy | The tunnel already passes this path, so nothing changes there. No form, script, cookie or picture |
| B14 | The deletion page names an email address of the owner. The operator checks the person by a reply and then runs one command | Google Play demands a way that does not need the app. A form would collect data, and a sign-in on the web would need a new Google client |
| B15 | The policy page answers 404 while its text contains the word DRAFT | A draft must not become public by mistake |
| B16 | The interface keeps needing WebView 111. Older ones show the static text of Phase 1 | The tools of the interface do not support older ones. WebView is updated through Google Play on Android 9 too |
| B17 | Fixed limits are proposals until measured on the owner's phone: see [Measurements](#measurements) | PRODUCT_REQUIREMENTS promises no figure without a measurement |
| B18 | Settings links to the policy page, which opens in the phone's browser. The link is there only if the build was given the address `FITNESS_POLICY_URL` | Google Play wants the policy reachable from the app. Until a lawyer has approved it there is nothing to show, and no dead link. The app itself loads nothing |
| B19 | Whatever the phone can store, a restore must accept. The export runs the check of the restore on itself before it says "ready". A single record that still fails is left out and counted on the screen | A file that turns out to be useless after the phone is lost is the worst fault of this feature. One odd record must not block all others |
| B20 | An imported workout that came from a file is not deleted because Health Connect does not know it | Health Connect on a new phone does not have the old IDs, so the first import would delete what was just restored |

## Migration `0007_data_exports.sql`

```sql
-- When the person last saved a file with all records (Phase 5). No row: never.
CREATE TABLE data_exports (
  id INTEGER PRIMARY KEY CHECK (id = 1),
  saved_at_ms INTEGER NOT NULL
);

-- 1: this row came from a file, and Health Connect on this phone has not delivered it yet.
ALTER TABLE imported_health_records ADD COLUMN restored INTEGER NOT NULL DEFAULT 0 CHECK (restored IN (0,1));
```

The API needs no migration.

## Types

New file `crates/contracts/src/data.rs`, with `pub mod data; pub use data::*;`. The macros `names!`, `answers!` and `requests!` move from `fitness.rs` to the beginning of `lib.rs`, before the modules. `typescript.rs` declares every type.

```rust
//! Export, restore, deletion and problem reports (Phase 5).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

names! {
    // Why the social part is or is not in the file.
    SocialPart { Included, LeftOut, Offline, Failed }
    // Page: the interface. App: Rust. Android: Kotlin. System: what Android says about the last end of the app.
    ProblemSource { Page, App, Android, System }
}

requests! {
    ExportPrepareRequest { with_social: bool }
    // "main.js:1:2345". No message, because a message can hold what a person typed.
    PageProblemRequest { place: String }
}

answers! {
    // Used for the phone, for a file, and for what a restore adds.
    DataCounts {
        activities: u32,
        routes: u32,
        sets: u32,
        routines: u32,
        exercises: u32,
        plans: u32,
        goals: u32,
        habits: u32,
        step_days: u32,
    }
    DataOverview {
        counts: DataCounts,
        // Part of `counts.activities`.
        imported: u32,
        first_date: Option<String>,
        database_bytes: i64,
        last_export_at_ms: Option<i64>,
    }
    ExportReady {
        counts: DataCounts,
        social: SocialPart,
        posts: u32,
        bytes: i64,
        // An open run, timer or gym workout is not in the file.
        open_left_out: bool,
        // Records that a restore would refuse (X22). Normally 0.
        left_out: u32,
    }
    ImportPreview {
        created_at_ms: i64,
        app_version: String,
        same_account: bool,
        in_file: DataCounts,
        to_add: DataCounts,
    }
    Problem { at_ms: i64, app_version: String, source: ProblemSource, place: String }
}
```

In `rest.rs`, not for the interface:

```rust
/// `GET /me/export?part=`: what no other route gives a person about themselves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ExportPart { Comments, Reactions, HiddenPosts, Reports, Account }

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportEntry {
    pub created_at_ms: i64,
    /// Null when there is none, or when the person cannot see that post any more.
    pub post_id: Option<Uuid>,
    /// The reaction, the reason of a report, or the event for `ACCOUNT`.
    pub value: Option<String>,
    /// The comment, or the details of a report.
    pub text: Option<String>,
}
```

### Commands

```rust
"data_overview": () => DataOverview,
"data_export_prepare": ExportPrepareRequest => ExportReady,
"data_export_save": () => bool,
"data_import_open": () => Option<ImportPreview>,
"data_import_apply": () => DataCounts,
"data_transfer_cancel": () => (),
"data_delete_local": () => DataOverview,
"problem_list": () => Vec<Problem>,
"problem_clear": () => (),
"problem_report": PageProblemRequest => (),
```

Two existing types grow: `PhonePage` in `fitness.rs` gets `Policy`, and `AppStatus` a last field `has_policy: bool`. For `POLICY`, Rust passes the built-in address with `phonePageOpen` as `url`, and Kotlin opens it with `ACTION_VIEW`. The address never comes from the interface. Without a browser: `CAPABILITY_UNAVAILABLE` with `policy`/`noBrowser`.

- `data_export_save` answers `false`, and `data_import_open` answers `null`, when the person closed Android's dialog.
- All `data_*` commands need a signed-in person, which works offline. `problem_*` work always, also before sign-in.
- After `data_import_apply` and `data_delete_local` the shell does the same as after `schedule_save`: rebuild the reminders, `alarmsReplace`, and `core.plan_changed()`. After `data_delete_local` also `restHide`.

### Functions in `mobile-core`

New modules `data.rs` (overview, deletion, one prepared transfer), `archive/{mod,format,write,read,social}.rs` and `problems.rs`.

```rust
/// One file that Kotlin has unpacked. `name` is its name inside the ZIP, `path` where it is now.
pub struct Unpacked { pub name: String, pub path: PathBuf, pub bytes: u64 }

impl MobileCore {
    pub async fn data_overview(&self) -> Result<DataOverview, CoreError>;
    pub async fn export_prepare(&self, now: &Now, app_version: &str, request: ExportPrepareRequest) -> Result<ExportReady, CoreError>;
    /// The folder to pack and the suggested file name. Fails with `transfer`/`gone` when nothing is prepared.
    pub fn export_ready(&self) -> Result<(PathBuf, String), CoreError>;
    pub async fn export_saved(&self, now: &Now) -> Result<(), CoreError>;
    /// An empty folder for Kotlin.
    pub async fn import_folder(&self) -> Result<PathBuf, CoreError>;
    pub async fn import_read(&self, now: &Now, files: Vec<Unpacked>) -> Result<ImportPreview, CoreError>;
    pub async fn import_apply(&self, now: &Now) -> Result<DataCounts, CoreError>;
    pub async fn transfer_cancel(&self);
    pub async fn data_delete_local(&self, now: &Now) -> Result<DataOverview, CoreError>;
    pub fn problems(&self) -> Vec<Problem>;
    pub fn problems_clear(&self) -> Result<(), CoreError>;
    /// Never fails: a report that cannot be written is dropped.
    pub fn problem_add(&self, problem: Problem);
}
/// In `problems.rs`, for the panic hook, which has no core.
pub fn write_panic(dir: &Path, app_version: &str, at_ms: i64, place: &str);
```

### Errors

| Code | Field and reason | When |
|---|---|---|
| `CONFLICT` | `transfer`/`busy` | Another export, restore or Android dialog is still at work |
| `NOT_FOUND` | `transfer`/`gone` | Nothing is prepared, for example after a restart of the app |
| `STORAGE` | `transfer`/`full` | No space on the phone or at the chosen place |
| `STORAGE` | `transfer`/`notSaved` | The file could not be written or did not pass the check after writing |
| `VALIDATION` | `file`/`notOurs` | Not a ZIP, or without a manifest of this app |
| `VALIDATION` | `file`/`newer` | `formatVersion` is higher than this app knows |
| `VALIDATION` | `file`/`damaged` | Anything else that breaks a rule under [Reading](#reading). Only when restoring, never when saving |
| `VALIDATION` | `file`/`tooLarge` | Over a limit below |
| `CONFLICT` | `activity`/`open` | Restore or deletion while a run, timer or gym workout is open. From Phase 2 |
| `CONFLICT` | `plans`/`limit`, `habits`/`limit` | After the restore there would be more than 50 plans that have not ended, or 20 habits |

`CoreError` gets `Transfer(&'static str)`, mapped as in the first four rows.

## The file

Name: `fitnesscircle-2026-12-25.zip`, with the local date. If the name exists, Android adds a number.

| Entry | Content |
|---|---|
| `README.txt` | In English and Vietnamese: what is inside, that it is private and not protected, and how to restore it |
| `manifest.json` | `Manifest` |
| `fitness/data.json` | `Archive`: everything except route points |
| `fitness/routes/<session-id>.gpx` | One for each run that has points |
| `fitness/activities.csv`, `fitness/sets.csv` | For spreadsheets. Not read when restoring |
| `social/profile.json`, `people.json`, `posts.json` | Own profile; friends, close friends, blocked people and requests; own posts with audience, times, reaction counts and number of comments |
| `social/comments.json`, `reactions.json`, `hidden-posts.json`, `reports.json`, `account.json` | Lists of `ExportEntry` |
| `social/pictures/profile.jpg`, `social/pictures/<media-id>.jpg` | Own pictures as the server has them |

**Left out**, and named in `README.txt`: an open activity, reminders already planned (they are made again), the health token, sign-in data, copies of other people's posts, unsent posts and drafts, and settings of the phone (language, theme).

### `format.rs`

```rust
use fitness_contracts::{ActivityKind, GoalKind, MuscleGroup, OccurrenceRef, SourceKind};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

macro_rules! rows {
    ($($name:ident { $($field:ident: $ty:ty),+ $(,)? })+) => { $(
        #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
        #[serde(rename_all = "camelCase", deny_unknown_fields)]
        pub struct $name { $(pub $field: $ty),+ }
    )+ };
}

rows! {
    // manifest.json
    Manifest {
        format: String,          // "fitnesscircle-export"
        format_version: u32,     // 1
        app_version: String,
        created_at_ms: i64,
        account_id: Uuid,
        social: bool,
    }

    // fitness/data.json. Everything is sorted by creation, then ID.
    Archive {
        activities: Vec<ActivityRow>,
        exercises: Vec<ExerciseRow>,
        routines: Vec<RoutineRow>,
        plans: Vec<PlanRow>,
        goals: Vec<GoalRow>,
        habits: Vec<HabitRow>,
        steps: Vec<StepsRow>,
        reminders: Option<RemindersRow>,
        // Imported workouts that the person deleted. Without them, the next import would bring them back.
        deleted_imports: Vec<OriginRow>,
    }
    ActivityRow {
        id: Uuid,
        activity_type: ActivityKind,
        title: Option<String>,
        source: SourceKind,
        started_at_ms: i64,
        ended_at_ms: i64,
        utc_offset_minutes: i32,
        active_ms: i64,
        distance_m: Option<f64>,
        avg_heart_rate_bpm: Option<i64>,
        notes: Option<String>,
        superseded_by: Option<Uuid>,
        overlap_reviewed: bool,
        occurrence: Option<OccurrenceRef>,
        created_at_ms: i64,
        updated_at_ms: i64,
        // Only for GYM, else empty.
        gym: Vec<WorkoutRow>,
        // Only for GPS.
        run: Option<RunRow>,
        // Only for HEALTH_CONNECT.
        origin: Option<OriginRow>,
    }
    WorkoutRow {
        id: Uuid,
        exercise_id: Uuid,
        target_sets: Option<u32>,
        target_reps: Option<u32>,
        rest_seconds: Option<u32>,
        sets: Vec<SetRow>,
    }
    SetRow { id: Uuid, reps: u32, weight_g: Option<i64>, completed_at_ms: i64 }
    RunRow {
        gap_ms: i64,
        no_signal_ms: i64,
        rejected_points: i64,
        route_deleted_at_ms: Option<i64>,
        // Number of points in fitness/routes/<id>.gpx. 0: there is no such file.
        points: u32,
        splits: Vec<SplitRow>,
    }
    SplitRow { distance_m: f64, active_ms: i64, pace_s_per_km: Option<u32>, has_gap: bool }
    OriginRow {
        external_id: String,
        source_package: String,
        source_name: Option<String>,
        source_device: Option<String>,
        source_device_kind: Option<String>,
        start_ms: i64,
        end_ms: i64,
        external_modified_ms: i64,
        imported_at_ms: i64,
        removed_at_source_ms: Option<i64>,
    }
    // Own exercises only. Built-in ones have the same ID on every phone.
    ExerciseRow {
        id: Uuid,
        name: String,
        muscle_group: MuscleGroup,
        archived_at_ms: Option<i64>,
        created_at_ms: i64,
        updated_at_ms: i64,
    }
    RoutineRow {
        id: Uuid,
        name: String,
        archived_at_ms: Option<i64>,
        created_at_ms: i64,
        updated_at_ms: i64,
        exercises: Vec<RoutineExerciseRow>,
    }
    RoutineExerciseRow {
        id: Uuid,
        exercise_id: Uuid,
        target_sets: Option<u32>,
        target_reps: Option<u32>,
        rest_seconds: Option<u32>,
    }
    PlanRow {
        id: Uuid,
        title: String,
        activity_type: ActivityKind,
        routine_id: Option<Uuid>,
        is_rest_day: bool,
        start_date: String,
        end_date: Option<String>,
        local_time: String,
        weekday_mask: i64,
        planned_minutes: Option<i64>,
        reminder_minutes_before: Option<i64>,
        created_at_ms: i64,
        updated_at_ms: i64,
        changes: Vec<PlanChangeRow>,
        done: Vec<PlanDoneRow>,
    }
    // Without a new date the workout was skipped, otherwise it was moved.
    PlanChangeRow { original_date: String, new_date: Option<String>, new_local_time: Option<String> }
    PlanDoneRow { original_date: String, done_at_ms: i64 }
    GoalRow {
        id: Uuid,
        kind: GoalKind,
        target: i64,
        paused: bool,
        effective_from: String,
        effective_to: Option<String>,
        created_at_ms: i64,
    }
    HabitRow {
        id: Uuid,
        name: String,
        days_per_week: i64,
        archived_at_ms: Option<i64>,
        created_at_ms: i64,
        updated_at_ms: i64,
        days: Vec<String>,
    }
    StepsRow { local_date: String, steps: i64, updated_at_ms: i64 }
    RemindersRow { enabled: bool, quiet_from: Option<String>, quiet_until: Option<String> }
}
```

- `run.points` counts the points. `accuracy_m` is not exported: nothing uses it after a run is finished. This is the only value that a restore loses.
- A session with a `schedule_id` but without `occurrence_date` gets `occurrence: null`.
- A later version may add fields with `#[serde(default)]` and raises `format_version`. A file of an older version must always stay readable. The file of version 1 made by the tests is kept in `crates/mobile-core/tests/files/` for this.

### CSV

UTF-8 with a byte order mark, comma, quotes by RFC 4180, CRLF, point as decimal sign. A text that begins with `=`, `+`, `-`, `@`, tab or return gets a `'` in front, so that a spreadsheet does not run it. An unknown value is an empty cell, never 0.

- `activities.csv`: `id,date,start,type,source,title,active_minutes,distance_km,avg_heart_rate,counted,notes`. `start` is local time with offset.
- `sets.csv`: `activity_id,date,exercise,set,reps,weight_kg`. A built-in exercise appears by its key.

### GPX 1.1

One `<trk>`, one `<trkseg>` for each part without a gap, one point on each line, in exactly this form:

```xml
<trkpt lat="10.7769" lon="106.7009"><ele>5.2</ele><time>2026-12-25T10:15:30.250Z</time></trkpt>
```

`<ele>` is missing when unknown. Numbers are written with Rust's shortest form that reads back as the same `f64`. The reader accepts only these lines, so it needs no XML library. A GPX file changed by another program is refused as `file`/`damaged`; the screen for restoring says that the file must be unchanged.

## Rules

### One transfer at a time

- X1. The private folder `transfer/` in the app's files holds one prepared export or one unpacked import. It belongs to the account that made it. It is emptied when the core starts, at a new transfer, after success, at `data_transfer_cancel`, at sign-out, and when the account closes.
- X2. A second command while one is working answers `transfer`/`busy`. `data_transfer_cancel` does not wait: it asks the running work to stop, and the work looks for this after each page, picture and route.
- X3. If Android ends the app while its dialog is open, the prepared transfer is gone and the person starts again.

### Making the file

- X4. The fitness part is read in one read transaction, so the file shows one moment. Only `COMPLETED` sessions. Routes are written one run after the other.
- X5. Social part, when asked for: `GET /me`; own picture; `GET /people` for `FRIENDS`, `CLOSE_FRIENDS`, `BLOCKED`, `RECEIVED`, `SENT` with all pages; `GET /users/{own id}/posts` with all pages; the picture of each post; `GET /me/export` for all five parts. One request after the other. On `RATE_LIMITED` wait as asked, at most 60 s each time and 10 times in all.
- X6. If anything of the social part fails, including 404 from an older server, the whole folder `social/` is removed and the export goes on. No connection gives `OFFLINE`, everything else `FAILED`. A partly filled social part is never saved. An answer that the session has ended is `FAILED`, too.
- X7. Limits, the same for writing and reading: 20,000 entries, 64 MB for one entry, 1 GB for the fitness part. A run of 24 hours has about 10 MB of GPX. An export over a limit is refused with `file`/`tooLarge`, because it could not be restored.
- X21. **Values are made fit for the file while writing.** In names, titles and notes, each control character except a line break becomes a space, then the text is trimmed; an optional text that is now empty becomes null, a required one becomes `?`. The four texts of `OriginRow` stay as they are, because `external_id` must match again. A `superseded_by` that points to a record that is itself replaced is written as the last one of that chain; one that points to nothing in the file becomes null, with `overlap_reviewed` false. An altitude that is not a finite number is written as unknown. The database is not changed.
- X22. **The export checks itself.** `check` of X10 runs on the finished `Archive`. Each record with a fault is left out with everything below it, and what refers to it is set to null, or left out too where null is not allowed (a workout with a refused exercise). This repeats until there is no fault, and `left_out` counts the left out entries of the lists in `Archive`. After the files are written, `export_prepare` reads the whole folder with the function that `import_read` uses. A fault there is a mistake in this app: the answer is `CoreError::Corrupt`, `transfer/` is emptied, and `ExportReady` is never sent.
- X8. `data_export_save` counts as saved only after Kotlin has read the whole written file again without an error. Then the time is stored in `data_exports` and `transfer/` is emptied. After an error the prepared files stay, so that the person can choose another place.

### Reading

The file is not trusted. Every rule is checked before the first row is written, in `import_read` and again in `import_apply`, which reads the same files.

- X9. Kotlin stores each entry under a number, so a name in the ZIP never becomes a path. Rust knows only `manifest.json`, `fitness/data.json` and `fitness/routes/<uuid>.gpx`. Other names below `fitness/` other than the two CSV files, or a name that appears twice, make the file damaged.
- X10. `check(&Archive, &Points) -> Vec<Fault>` in `read.rs` is the only list of rules, for saving and restoring. `Fault` names the list and the record. When restoring, one fault makes the file damaged. The rules accept everything that the database can hold:

| Value | Rule |
|---|---|
| `format`, IDs, references | `format` is `fitnesscircle-export`. Every ID is a UUID and used once. No own exercise has a built-in ID. Every reference exists in the file or is a built-in exercise. `supersededBy` points to an activity that has none itself |
| Times and dates | Can be read, and lie in the years 1 to 9999, also after adding the offset. No other limit: a clock can have been wrong by years, and plans may lie far ahead. An end is not before its start. Offset -1,080 to 1,080 minutes |
| Texts | No control characters except line breaks. Lengths as in Phases 2 to 4. The texts of `OriginRow` have neither rule; X7 limits them |
| Activities | `active_ms` 0 to 48 hours; distance 0 or more and finite, and at most 1,000 km except for `GPS`; heart rate 20 to 260. `gym`, `run` and `origin` only for the source they belong to, and they may be missing |
| Steps | 0 to 4,294,967,295 for a day, the range of the type in Phase 3 |
| Runs | `points` equals the points in the GPX file. At most 200,000 points and 2,000 splits. Coordinates in the range of the `CHECK` rules |
| Everything else | The `CHECK` rules and the numbers of Phases 2 to 4 |

- X11. `same_account` compares the account ID. A different one is allowed after a warning, because a person whose account was deleted gets a new ID.
- X12. `to_add` in the preview is calculated with the same function that later writes, in a transaction that is rolled back.

### Restoring

One transaction in this order. Everything keeps its ID and times.

1. Own exercises, then routines, then plans. An ID that exists is left out with everything below it.
2. Activities, first without `superseded_by`. Left out are: an ID that exists, and an `external_id` that is known on the phone, even as deleted.
3. Rows of `imported_health_records` that belong to an activity get `restored = 1`, see [After connecting again](#after-connecting-again). `local_date` is calculated from start and offset. `recorder_state` is `{}`, `current_segment` is the last one, `accepted_points` is the number of points. Nothing reads these for a finished run; a test shows it.
4. `superseded_by`, if both activities are there now. If the other one was left out, the link is dropped and `overlap_reviewed` becomes 0.
5. If the phone had any completed activity before, call `overlap::resolve` for each new activity that is not reviewed, oldest first. Otherwise the links of the file stay as they are.
6. `deleted_imports` whose `external_id` is unknown, with `session_id` NULL.
7. Goals of a kind only if the phone has none of that kind. Habits by ID, with their days. Steps of days that the phone does not have. Reminder settings only if there are none.
8. Check the limits of 50 plans and 20 habits. Any error rolls back everything.

Afterwards `empty_journal` and `transfer/` is emptied. The Health Connect connection is not restored; the person connects again. A workout that Health Connect then delivers under another ID meets the overlap rule of Phase 3 and counts once.

Things that the person deleted on this phone after saving the file come back, except imported workouts. The preview says so.

### After connecting again

Connecting is always a full reading, which in Phase 3 deletes known sessions that Health Connect does not return. Three additions to `health.rs`:

- X23. Deletion because of absence takes only rows with `restored = 0`.
- X24. When Health Connect delivers a known `external_id` in any reading, `restored` becomes 0, also when nothing else changes or the stored version is newer. From then on the rules of Phase 3 apply.
- X25. A deletion that Health Connect names by ID applies as before, also to a row with `restored = 1`.

### Deleting all fitness records

X13. Refused while an activity is open. One transaction, then `empty_journal`:

```sql
DELETE FROM activity_sessions;
DELETE FROM workout_schedules;
DELETE FROM gym_routines;
DELETE FROM exercises WHERE is_custom = 1;
DELETE FROM fitness_goals;
DELETE FROM habits;
DELETE FROM imported_health_records;
DELETE FROM daily_steps;
DELETE FROM reminder_settings;
DELETE FROM data_exports;
UPDATE health_connection SET connected = 0, read_types = '', changes_token = NULL,
  last_attempt_ms = NULL, last_success_ms = NULL, last_failed = 0;
```

Health Connect is disconnected, otherwise the next import would bring 30 days back. Account, posts, drafts and phone settings stay. A test lists all tables of the schema, so that a new table must be named as deleted or kept.

### Problems (`problems.rs`)

- X14. File `problems.json` in the app's folder, not below an account: at most 20 entries, the oldest leave first. Kept 30 days. Deleted by `problem_clear`, and when an account is deleted.
- X15. `place` has at most 300 characters of `A-Z a-z 0-9 . _ : $ / - ( ) ,` and spaces; everything else becomes `?`. It never holds an error message.

| Source | Written by | Place |
|---|---|---|
| `PAGE` | `window` events `error` and `unhandledrejection`, through `problem_report` | Script, line and column of the first stack line. At most 5 for each start of the app |
| `APP` | A panic hook set before Tauri starts | Rust file and line. The hook then calls the one that was there |
| `ANDROID` | `Thread.setDefaultUncaughtExceptionHandler`, set once by the plugin and by `RecordingService` | Class of the exception and the first 5 lines of the stack below `vn.fluxion.fitnesscircle`. Written to `problem-android.json`, which Rust adds and deletes at the next start. Then the earlier handler is called, so Android ends the app as usual |
| `SYSTEM` | `ActivityManager.getHistoricalProcessExitReasons`, Android 11 and later | `CRASH_NATIVE` or `ANR`. Only an exit newer than the last one seen; its time is kept in `problems.json`. Normal ends and lack of memory are not problems |

- X16. After an entry of `APP`, `ANDROID` or `SYSTEM`, the next start shows the notice "FitnessCircle stopped unexpectedly last time" once, with a link to the problem screen.
- X17. If a screen of the interface fails while drawing, a Svelte `<svelte:boundary>` in `Shell.svelte` shows "This screen could not be shown" with "Try again" and "Go to start". A run goes on, because the service records it.

### Error texts

- X18. `crates/contracts/src/errors.rs` holds `pub const FIELD_ERRORS: &[(&str, &str)]` with every pair of field and reason, sorted. `export-types` writes it to `bindings.ts` as `FIELD_ERRORS`.
- X19. The two places through which every error leaves Rust, `From<&CoreError> for IpcError` and `IntoResponse for ApiError`, contain `debug_assert!` that the pair is in the list. Pairs that came from the server (`Refused`) are not asserted, because a newer server may know more. In release builds an unknown pair is passed on and the general text appears.
- X20. A Vitest test asks for each pair the text that `describe` and `fieldText` would show, in both languages. A pair without a text of its own must be in a short list in the test that names why the general text is enough. Every `ErrorCode` already needs a text, which the type check demands.

## API

| Route | For | Answer |
|---|---|---|
| `GET /api/v1/me/export?part=COMMENTS&cursor=` | `Member`, only about themselves | `Page<ExportEntry>`, oldest first, 50 at a time, limit `Read` |
| `GET /api/v1/pages/delete-account` | Everyone | HTML |
| `GET /api/v1/pages/privacy` | Everyone | HTML, or 404 while it is a draft |

**`/me/export`** (new file `services/api/src/export.rs`)

| `part` | Rows | `value` | `text` |
|---|---|---|---|
| `COMMENTS` | Own comments, also those removed by moderation | none | The words |
| `REACTIONS` | Own reactions | `CHEER`, `STRONG`, `FIRE`, `HEART` | none |
| `HIDDEN_POSTS` | Posts the person has hidden | none | none |
| `REPORTS` | Own reports. The result is not told | The reason | Own details |
| `ACCOUNT` | Three rows | `CREATED`, `ADULT_CONFIRMED`, `TERMS_ACCEPTED <version>` | none |

`post_id` is `CASE WHEN can_view_post($1, post_id) THEN post_id END`, and always null for `REPORTS` and `ACCOUNT`. The row itself stays, because it is the person's own. The cursor is time and ID; the ID is the comment, the post or the report. An unknown `part` is 400.

**Pages** (new files `services/api/src/pages.rs`, `services/api/pages/{delete-account,privacy}.html`)

- Each file is built into the program with `include_str!`. English first, then Vietnamese, with links to jump. The texts are in [web-pages.md](014-beta-readiness/web-pages.md) and [privacy-policy-draft.md](014-beta-readiness/privacy-policy-draft.md).
- New setting `CONTACT_EMAIL`. Without it both pages answer 404. The API refuses to start when it is set to something other than one plain address (`[A-Za-z0-9._+-]+@[A-Za-z0-9.-]+`). It replaces `{contact}`.
- Around the address stand `<!--email_off-->` and `<!--/email_off-->`. Otherwise Cloudflare replaces it with a script, which the next line forbids, and nobody could read it.
- Headers: `Content-Type: text/html; charset=utf-8`, `Content-Security-Policy: default-src 'none'; style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'`, `Referrer-Policy: no-referrer`, `X-Content-Type-Options: nosniff`, `Cache-Control: public, max-age=3600`.
- Limit `check_anonymous`. The log has the route, status and time as for every request, and no address. Cloudflare sees the visitor's address, and the policy says so.
- `privacy.html` holds the draft mark until a lawyer's text replaces it (B15).

**Operator commands**, in the API's container, for a request by email:

| Command | Effect |
|---|---|
| `fitness-api find-account` | Reads one email address from standard input, so that it is not in the shell history. Asks the sign-in service (`GET /admin/users?filter=`), compares the address exactly and without upper or lower case, and prints user ID and username, or that there is none. Several matches are an error |
| `fitness-api erase-account <user-id>` | The same as `POST /me/deletion`, through the same function, without the fresh sign-in. Also for a person without a profile. Repeating is harmless |

Neither writes the address or the username to the log. The parameter `filter` must be confirmed with the sign-in service of `services/dev` before it is used; if version 2.189.0 does not have it, read the pages of `/admin/users` instead.

**Tests**: three entries in `tests/matrix.rs`. `/me/export` is `OWN_200`, and one test for each part shows that the answer holds only own rows and no post ID that the person may not see. The two pages answer 200 to everybody, also signed out, like `/health`; the matrix reads their body as text. `FIELDS` gets `postId value text`. `log_of_a_visit.rs` visits the pages with an invented address and finds it nowhere.

**Order**: deploy the API first, then the app. The installed Phase 1 app uses none of these routes.

## Kotlin

| Plugin command | Request | Answer |
|---|---|---|
| `transferSave` | `{ folder, name }` | `{ value: true }`, or `false` when closed |
| `transferOpen` | `{ folder, skip: ["social/"], maxEntries, maxEntryBytes, maxTotalBytes }` | `{ value: null }` when closed, or `{ value: [{ name, path, bytes }] }` |
| `lastExit` | none | `{ value: null }` or `{ value: { atMs, reason } }`, reason `CRASH`, `CRASH_NATIVE` or `ANR`. Always null below Android 11 |

New file `Transfer.kt`.

- K1. `transferSave`: `ACTION_CREATE_DOCUMENT`, `CATEGORY_OPENABLE`, type `application/zip`, `EXTRA_TITLE`, `EXTRA_LOCAL_ONLY`. Packs on a worker thread, `README.txt` and `manifest.json` first. Then it opens the saved document again and reads every entry to its end, which checks the checksums, and compares the number of entries. After any error it deletes the document.
- K2. `transferOpen`: `ACTION_OPEN_DOCUMENT` with `application/zip`, `application/x-zip-compressed` and `application/octet-stream`. Reads from the stream; entries that begin with a name in `skip`, and folders, are passed over. Files are written as `0`, `1`, `2` and so on into `folder`. The limits count bytes while reading and do not trust the sizes in the ZIP. For skipped entries the same limit for one entry applies, and they do not count to the total. The app asks for no lasting permission to the document.
- K3. Error names: `BUSY`, `UNREADABLE_FILE`, `TOO_LARGE`, `STORAGE_FULL` (`ENOSPC`), `NOT_SAVED`. The Rust side has `enum TransferError` like `PhotoError`. Never a name or a place of the document.
- K4. Only one Android dialog at a time. The rule for pictures (`openPicture`, `checkOpenPicture`) becomes a small class used by both, so an activity that was closed under the dialog gives the answer "closed".
- K5. If the phone has no app for the dialog: `UNAVAILABLE`, shown as `CAPABILITY_UNAVAILABLE` with `transfer`/`noFiles`.

Rust handles in `plugins/android-platform/src/lib.rs`:

```rust
pub async fn transfer_save(&self, folder: &Path, name: &str) -> Result<bool, TransferError>;
pub async fn transfer_open(&self, folder: &Path, limits: &TransferLimits) -> Result<Option<Vec<UnpackedEntry>>, TransferError>;
pub async fn last_exit(&self) -> Result<Option<LastExit>, PlatformError>;
```

## Screens

New folder `apps/mobile/src/features/data/`. Routes: `data`, `data-export`, `data-import`, `problems`. `Settings.svelte` gets a section "Your data" with the first one, above "Account", and at the end "Problems" and, when `hasPolicy`, "Privacy policy". `problems` is also reachable while signed out, from the welcome screen's version line.

**`DataScreen.svelte`** (`data`): what exists, where it is, and what can be done with it.

| Row | Where | Value | Action |
|---|---|---|---|
| Workouts, gym sets and notes | This phone only | Numbers, first date | Open activities |
| Runs and routes | This phone only | Number of routes | Run history |
| Heart rate, workouts and steps from Health Connect | This phone only | Number imported, days with steps | Health Connect screen |
| Plans, goals and habits | This phone only | Numbers | Plan, goals |
| Profile, friends, posts, comments | Server | none, so it needs no connection | Settings, delete content |
| Google account details | Sign-in service on the server | "Email, name, picture address, sign-ins" | Delete account |
| Copies of friends' posts | This phone, 7 days at most | none | Text only |

Below: "Last saved file" with date or "Never", then the buttons "Save a file", "Restore from a file", and in a section of its own "Delete all fitness records on this phone".

States: loading; loaded; reading failed with "Try again". No records: "No fitness records yet", and "Save a file" still works for the social part. Deletion asks in words with a second button, as in `DeleteData.svelte`, without a Google sign-in, because nothing on the server changes. It shows the numbers that will go and offers to save a file first.

**`ExportScreen.svelte`** (`data-export`)

| State | Shows |
|---|---|
| Choose | What will be in the file. Checkbox "Also my profile, posts and pictures (needs internet)", off at first. The warning. Button "Prepare the file" |
| Preparing | Spinner, "This can take a few minutes. Keep the app open.", button "Cancel" |
| Ready | Counts, size, what happened to the social part, whether an open activity was left out, and `export.leftOut` when `leftOut` is above 0. Buttons "Choose where to save" and "Cancel" |
| Saving | Spinner |
| Saved | "Saved." and the advice to copy the file to a computer or USB stick |
| Closed dialog | Back to Ready without an error |
| Error | `ErrorBox`. After `transfer`/`full` and `notSaved` still Ready, after `gone` back to Choose |

**`ImportScreen.svelte`** (`data-import`): explanation and "Choose a file"; reading; preview with "In the file" and "Will be added", date and version of the file, a warning for another account, and the sentence about deleted things; "Add to this phone"; restoring; done with the numbers. If nothing is to add: "Everything in this file is already on this phone" and no button. Android's back button during work asks nothing and cancels before the last step; the last step cannot be cancelled and the screen says so.

**`ProblemsScreen.svelte`** (`problems`): explanation that nothing was sent; list with time, version, source and place; "Copy" and "Delete". Copying uses `navigator.clipboard.writeText`; if it is refused, the text is selected instead. Empty: "No problems written down."

### Texts

New file `apps/mobile/src/lib/i18n/data.ts`, with the test for equal keys. Error texts go to `fields.ts`.

| Key | English | Vietnamese |
|---|---|---|
| `data.title` | Your data | Dữ liệu của bạn |
| `data.onPhone` | Only on this phone | Chỉ trên điện thoại này |
| `data.onServer` | On the FitnessCircle server | Trên máy chủ FitnessCircle |
| `data.copies` | Copies for 7 days at most | Bản sao, tối đa 7 ngày |
| `data.workouts` | Workouts, gym sets and notes | Buổi tập, hiệp tập gym và ghi chú |
| `data.routes` | Runs and routes | Buổi chạy và đường chạy |
| `data.health` | Heart rate, workouts and steps from Health Connect | Nhịp tim, buổi tập và số bước từ Health Connect |
| `data.plans` | Plans, goals and habits | Kế hoạch, mục tiêu và thói quen |
| `data.social` | Profile, friends, posts and comments | Hồ sơ, bạn bè, bài đăng và bình luận |
| `data.google` | Google account: email, name, picture address, sign-ins | Tài khoản Google: email, tên, địa chỉ ảnh, các lần đăng nhập |
| `data.friendsCopies` | Copies of friends' posts | Bản sao bài đăng của bạn bè |
| `data.empty` | No fitness records yet | Chưa có dữ liệu tập luyện |
| `data.lastSaved` | Last saved file: {date} | Lần lưu tệp gần nhất: {date} |
| `data.neverSaved` | You have never saved a file. If this phone is lost, your fitness records are lost too. | Bạn chưa từng lưu tệp. Nếu mất điện thoại này, dữ liệu tập luyện cũng mất. |
| `data.save` | Save a file | Lưu ra tệp |
| `data.restore` | Restore from a file | Khôi phục từ tệp |
| `data.delete` | Delete all fitness records on this phone | Xóa toàn bộ dữ liệu tập luyện trên điện thoại này |
| `data.delete.explain` | This deletes {activities} workouts, all routes, sets, plans, goals, habits, own exercises, imported health data and steps. Health Connect is disconnected here. Your account, friends and posts stay. This cannot be undone. | Thao tác này xóa {activities} buổi tập, mọi đường chạy, hiệp tập, kế hoạch, mục tiêu, thói quen, bài tập tự tạo, dữ liệu sức khỏe đã nhập và số bước. Ứng dụng ngắt kết nối Health Connect. Tài khoản, bạn bè và bài đăng vẫn còn. Không thể hoàn tác. |
| `data.delete.other` | Data in Health Connect itself and files you saved are not deleted. | Dữ liệu trong chính Health Connect và các tệp bạn đã lưu không bị xóa. |
| `data.delete.confirm` | Delete everything | Xóa tất cả |
| `data.delete.done` | All fitness records on this phone were deleted. | Đã xóa toàn bộ dữ liệu tập luyện trên điện thoại này. |
| `export.what` | The file holds all your workouts, sets, routes, plans, goals, habits, heart rate and steps, in formats that other programs can read. | Tệp chứa mọi buổi tập, hiệp tập, đường chạy, kế hoạch, mục tiêu, thói quen, nhịp tim và số bước, ở định dạng mà chương trình khác đọc được. |
| `export.warning` | The file is not protected. It shows where you ran and your health data. Keep it in a safe place and do not send it to others. | Tệp không được bảo vệ. Tệp cho thấy nơi bạn chạy và dữ liệu sức khỏe. Hãy cất ở nơi an toàn và đừng gửi cho người khác. |
| `export.withSocial` | Also my profile, posts and pictures (needs internet) | Kèm hồ sơ, bài đăng và ảnh của tôi (cần mạng) |
| `export.prepare` | Prepare the file | Chuẩn bị tệp |
| `export.wait` | This can take a few minutes. Keep the app open. | Có thể mất vài phút. Hãy để ứng dụng mở. |
| `export.ready` | The file is ready: {size} | Tệp đã sẵn sàng: {size} |
| `export.social.included` | With your profile, {posts} posts and their pictures | Có hồ sơ, {posts} bài đăng và ảnh |
| `export.social.leftOut` | Without your profile and posts | Không có hồ sơ và bài đăng |
| `export.social.offline` | Without your profile and posts, because there is no internet. You can save this file now and make another one later. | Không có hồ sơ và bài đăng vì không có mạng. Bạn có thể lưu tệp này ngay và tạo tệp khác sau. |
| `export.social.failed` | Without your profile and posts, because the server did not give them. Try again later. | Không có hồ sơ và bài đăng vì máy chủ không trả về. Hãy thử lại sau. |
| `export.openLeftOut` | The activity that is still open is not in the file. | Hoạt động đang mở không có trong tệp. |
| `export.leftOut` | {count} records have values that cannot be restored. They are not in the file and stay on this phone. | {count} mục có giá trị không khôi phục được. Chúng không có trong tệp và vẫn ở trên điện thoại này. |
| `export.choosePlace` | Choose where to save | Chọn nơi lưu |
| `export.saved` | Saved. | Đã lưu. |
| `export.copyIt` | Copy it to a computer or USB stick. If it stays only on this phone, it is lost together with the phone. | Hãy chép sang máy tính hoặc USB. Nếu chỉ nằm trên điện thoại này, tệp sẽ mất cùng điện thoại. |
| `import.what` | Choose a file that FitnessCircle saved, unchanged. Nothing on this phone is replaced. | Chọn tệp do FitnessCircle lưu và chưa bị sửa. Không có gì trên điện thoại này bị thay thế. |
| `import.choose` | Choose a file | Chọn tệp |
| `import.from` | Saved on {date} | Lưu ngày {date} |
| `import.inFile` | In the file | Trong tệp |
| `import.toAdd` | Will be added | Sẽ được thêm |
| `import.otherAccount` | This file comes from another account. Continue only if it is yours. | Tệp này từ một tài khoản khác. Chỉ tiếp tục nếu đó là tệp của bạn. |
| `import.deletedReturn` | Things that you deleted here after saving the file come back. | Những mục bạn đã xóa sau khi lưu tệp sẽ quay lại. |
| `import.noSocial` | Posts and friends are not restored. They are on the server. | Bài đăng và bạn bè không được khôi phục. Chúng ở trên máy chủ. |
| `import.add` | Add to this phone | Thêm vào điện thoại này |
| `import.working` | Restoring. This cannot be stopped now. | Đang khôi phục. Lúc này không thể dừng. |
| `import.nothing` | Everything in this file is already on this phone. | Mọi thứ trong tệp này đã có trên điện thoại. |
| `import.done` | Added {activities} workouts and {plans} plans. Connect Health Connect again if you used it. | Đã thêm {activities} buổi tập và {plans} kế hoạch. Hãy kết nối lại Health Connect nếu bạn từng dùng. |
| `problems.title` | Problems | Sự cố |
| `problems.what` | When the app stops unexpectedly, it writes down when and at which place in its code. This stays on your phone. Nothing is sent. | Khi ứng dụng dừng bất ngờ, ứng dụng ghi lại thời điểm và vị trí trong mã. Thông tin này ở lại trên điện thoại. Không có gì được gửi đi. |
| `problems.empty` | No problems written down. | Chưa ghi nhận sự cố nào. |
| `problems.copy` | Copy | Sao chép |
| `problems.copied` | Copied. | Đã sao chép. |
| `problems.clear` | Delete the list | Xóa danh sách |
| `problems.notice` | FitnessCircle stopped unexpectedly last time. | Lần trước FitnessCircle đã dừng bất ngờ. |
| `problems.show` | Show | Xem |
| `problems.screen` | This screen could not be shown. | Không hiển thị được màn hình này. |
| `problems.home` | Go to start | Về trang đầu |
| `settings.policy` | Privacy policy (opens the browser) | Chính sách quyền riêng tư (mở trình duyệt) |
| `field.policy.noBrowser` | This phone has no browser. | Điện thoại này không có trình duyệt. |
| `field.transfer.busy` | Another file is still being prepared. Wait or cancel it. | Một tệp khác đang được chuẩn bị. Hãy chờ hoặc hủy. |
| `field.transfer.gone` | The prepared file is gone. Start again. | Tệp đã chuẩn bị không còn. Hãy làm lại. |
| `field.transfer.full` | There is not enough space. Free some storage or choose another place. | Không đủ dung lượng. Hãy giải phóng bộ nhớ hoặc chọn nơi khác. |
| `field.transfer.notSaved` | The file was not saved. Choose another place and try again. | Chưa lưu được tệp. Hãy chọn nơi khác và thử lại. |
| `field.transfer.noFiles` | This phone has no app for choosing files. | Điện thoại này không có ứng dụng chọn tệp. |
| `field.file.notOurs` | This is not a file saved by FitnessCircle. | Đây không phải tệp do FitnessCircle lưu. |
| `field.file.newer` | A newer version of FitnessCircle made this file. Update the app first. | Tệp này do phiên bản FitnessCircle mới hơn tạo. Hãy cập nhật ứng dụng trước. |
| `field.file.damaged` | This file is damaged or was changed. Nothing was added. | Tệp này bị hỏng hoặc đã bị sửa. Chưa thêm gì. |
| `field.file.tooLarge` | This file is too large. | Tệp này quá lớn. |
| `field.plans.limit` | There would be more than 50 active plans. End some plans first. | Sẽ có hơn 50 kế hoạch đang dùng. Hãy kết thúc bớt trước. |
| `field.habits.limit` | There would be more than 20 habits. Archive some first. | Sẽ có hơn 20 thói quen. Hãy lưu trữ bớt trước. |

Names of other counts reuse the existing texts of Phases 2 to 4. "Cancel", "Try again" and "Delete" exist already.

## Accessibility

Every screen of Phases 1 to 5, in both languages. The list of screens is the `Route` union; the test fails when a route has no entry.

| Point | Rule | How it is checked |
|---|---|---|
| Names | Every button, link, field, switch and picture with a meaning has a name in the chosen language. Decoration is hidden | `src/test/accessibility.test.ts` opens every route with invented data and reads the names with `computeAccessibleName` from `dom-accessibility-api`, which Testing Library already brings |
| Structure | One `h1` for each screen, no skipped levels, `lang` on the page, no `tabindex` above 0 | Same test |
| Focus | After a change of screen on the heading, in a dialog inside it, after closing on what opened it | Same test |
| Messages | Errors `role="alert"`; saved, added and ready `role="status"`. Numbers that run, such as a timer, are not announced each second | Same test |
| Charts and routes | The same facts as text beside them | Same test: every `svg` has a name or is hidden with text next to it |
| Contrast | 4.5 to 1 for text, 3 to 1 for large text, icons, borders of fields and focus, in both themes | `contrast.test.ts`, extended by the pairs of Phases 2 to 5 |
| Touch | At least 48 by 48 dp, and 8 dp between "Delete" and other controls | On the emulator with a script in the page that measures every control |
| Size of text | 200% (`adb shell settings put system font_scale 2.0`) at a width of 320 dp: nothing is cut off, no scrolling sideways, every control reachable | Emulator, by hand, with pictures of invented data |
| Movement | With "Remove animations", nothing slides or fades | CSS `prefers-reduced-motion`, and once by hand |
| TalkBack | The 8 journeys of the [device protocol](014-beta-readiness/device-protocol.md) | A person on a real phone |

## Measurements

Script `scripts/measure-app.sh`, only for an emulator (it refuses a phone unless `--phone` is given). It prints a table and writes no file.

| What | How | Proposed limit |
|---|---|---|
| Cold start | Optimized build. 20 times `am force-stop`, 5 s wait, `am start -S -W`; median and 90th percentile of `TotalTime` | Emulator Android 17: median 1.0 s, 90th percentile 1.5 s. S1 measured 0.68 s and 1.02 s at most |
| Usable | The same starts, until the log line `ready` of the shell, which has only that word | Median 2.0 s |
| Large history | The same with the invented database of 1,000 activities, 15,000 sets and 300 runs with 3,000 points each | At most 0.3 s slower |
| Memory | `dumpsys meminfo` for app and WebView, after 5 minutes of opening every tab | At most 20% above the first value |
| Size | `scripts/build-android.sh` prints it | 30 MB |
| Export and restore of the large history | Rust test, marked `#[ignore]`, optimized build on this Mac | 10 s and 20 s, and below 300 MB of memory |
| Background | 10 minutes with the screen off and no open activity: `dumpsys batterystats` and `alarm` | No wake lock, no location request, no alarm besides reminders and their daily renewal, less than 2 s of processor time |
| Run | The same with a run and positions fed by the emulator | One wake lock while recording, none while paused, at most 1 position a second |

An emulator shows no battery use. The figure in percent for each hour comes from the [field protocol](013-running-tracker/field-protocol.md) of Phase 4. A missed limit is written down and decided, not hidden.

`TotalTime` ends with the first picture of the window, which may be empty. Therefore "Usable" is measured too.

## Security pass

| Point | Finding on 2026-12-25 | What to do |
|---|---|---|
| Jackson 2.15.3, brought by Tauri's Android part | OSV lists 12 advisories for `jackson-databind` and 3 for `jackson-core`. All are fixed in 2.18.11 or earlier. Whether one can be reached here was not examined; the messages come only from our own Rust code | Raise both to 2.18.13 with `constraints` in the app's `build.gradle.kts`. Then run every instrumented test, because Jackson carries all plugin messages |
| Other Android libraries named in our Gradle files | OSV lists none for the versions in use. Libraries that these bring themselves were not looked up | The new script below looks at all |
| Tauri's file provider | `file_paths.xml` allows the whole shared storage and the whole cache. The provider is not exported, but it is wider than needed. Only the file chooser of a web page uses it, and our page has none | Both entries are replaced by one folder that does not exist, `<cache-path name="unused" path="unused/" />`. Our camera has its own provider |
| Gradle libraries were never scanned | A gap in TEST_STRATEGY | `scripts/check-android-libraries.sh`: a Gradle task lists the resolved release libraries; a small Python script with the standard library only asks `api.osv.dev` about names and versions. It sends nothing about this project. No account, no cost. Any advisory fails, unless it is in `scripts/android-advisories.txt` with reason and date. In CI and `check-all.sh` |
| `cargo deny`, `pnpm audit` | Exist | Run once more on the release commit |

`cargo deny` and `pnpm audit` ask free public databases in the same way, so this is no new kind of outside service. It is a tool for building, not part of the app.

**Release checks** added to `scripts/build-android.sh`, all on the finished file:

1. The list of permissions equals the one in `scripts/android-permissions.txt`, exactly. A new permission fails the build.
2. `debuggable`, `allowBackup` and `usesCleartextTraffic` are not true. The exported components are the start activity, the health rationale and what Android itself must reach, by a fixed list.
3. `ACCESS_BACKGROUND_LOCATION`, `AD_ID` and every Health Connect write permission are not there.
4. No email address, no `localhost` address and no private key inside.
5. `FITNESS_POLICY_URL` must be an https address if set, and must be set with `--bundle`.
6. With `--bundle` it makes an App Bundle for Google Play with the same checks, and signs it with `jarsigner`.
7. `versionCode` must be higher than the one given in `FITNESS_LAST_VERSION_CODE`, if set. Tauri makes it from the version, so 0.5.0 gives 5000.

**Logs.** `redaction.rs` gets an export, a restore of a damaged file and a panic with an invented text; none of the values may appear. Kotlin: a test runs export and restore and reads the app's own log for the document's name.

**A read by hand** goes through every row of SECURITY_MODEL and writes "holds", with the test, or "does not hold" into `validation.md`.

## Old WebView and Android 9 to 13

| Android | WebView | How | State today |
|---|---|---|---|
| 9 | 66 as delivered on the emulator | `fitness_api28`: the update text appears within 10 s, in both languages, without a crash. Nothing else is promised | Can run here |
| 9 | 111 or later | A phone or emulator with Google Play that has updated it | Owner |
| 10 to 13 | 111 or later | Start, sign-in, reminder after a restart, picture picker, export and restore, permission for notifications on 13, Health Connect app from Google Play | Owner. No system image for these versions is installed on this Mac. Each is a download of more than a gigabyte that the owner decides |
| 17 | As delivered | `fitness_api37`: everything | Can run here |

- W1. Kotlin calls no function above Android 9 without a check. Android Lint's `NewApi` is an error, and the build fails on it.
- W2. Every feature that is missing below a version has its state: `lastExit` below 11, permission for notifications below 13, Health Connect inside Android below 14, the photo picker, which Google's library replaces by the file dialog.
- W3. The interface runs in Chromium 111 only as far as the build target says so. If the owner cannot test it, DEVICE_COMPATIBILITY says "Unverified".
- W4. Until a version is tested, the store listing does not name it. If the owner has no device below 14 at the time of the beta, `minSdk` can be raised for it. This is the owner's decision.

## Documents for Google Play

All are in [014-beta-readiness](014-beta-readiness/spec.md). They are prepared answers. Only the owner enters and sends them.

| File | Content |
|---|---|
| [play-declarations.md](014-beta-readiness/play-declarations.md) | Data safety, health, Health Connect, location, foreground service, user content, age, account deletion, test before release |
| [privacy-policy-draft.md](014-beta-readiness/privacy-policy-draft.md) | English and Vietnamese, for a lawyer |
| [web-pages.md](014-beta-readiness/web-pages.md) | Text of the page for deleting an account |
| [release-signing.md](014-beta-readiness/release-signing.md) | The key, the release, the change of key on the test phone |
| [restore-rehearsal.md](014-beta-readiness/restore-rehearsal.md) | Phone and server |
| [device-protocol.md](014-beta-readiness/device-protocol.md) | TalkBack, text size, Android versions |

## Files and owners

Work starts after the code of Phases 2 to 4 is merged. The workers do not wait for each other.

| Owner | Files |
|---|---|
| Fixed before work starts, one commit | `crates/contracts/src/{lib,data,fitness,rest,errors,typescript}.rs`, `bindings.ts`, `crates/mobile-core/migrations/0007_data_exports.sql`, empty commands |
| Core | `crates/mobile-core/src/{data,problems,health,error,core,accounts,lib}.rs`, `src/archive/**`, `crates/mobile-core/tests/{archive,data,problems,health_import,redaction,storage}.rs`, `tests/files/**` |
| API | `services/api/src/{export,pages,config,main,auth,account,error,lib}.rs`, `services/api/pages/**`, `services/api/tests/{export,pages,matrix,log_of_a_visit}.rs` |
| Kotlin and shell | `plugins/android-platform/**`, `apps/mobile/src-tauri/**` including `gen/android` |
| Screens | `apps/mobile/src/features/data/**`, `features/settings/Settings.svelte`, `lib/i18n/{data,fields}.ts`, `router.svelte.ts`, `Shell.svelte`, `main.ts`, `lib/errors.ts`, all `*.test.ts` |
| Scripts | `scripts/**`, `.github/workflows/ci.yml`, `.env.example` |
| Integration, at the end | `docs/**`, `specs/014-beta-readiness/{tasks,validation}.md` |

An accessibility fault in an older screen is repaired by the screen worker, an error pair without a text too.

## Acceptance for the phase

- **Q1** Export, deletion of all local records and restore give the same `Archive` again, field by field, for one record of every kind, an unusual text in Vietnamese, a missing value of every optional field, and a run over midnight in another time zone.
- **Q2** Restoring twice adds nothing the second time. Restoring onto a phone with other records changes none of them.
- **Q3** For each of these files the phone's database is byte for byte as before: cut in the middle, one changed byte, entry named `../active-account`, two manifests, a text of 100 MB packed into a few KB, a newer format, a reference to nothing, a CSV only.
- **Q4** In airplane mode, everything but the social part works, and the screen says what is missing.
- **Q5** The export of person A never holds an ID, a name or a picture that A cannot see today.
- **Q6** After deleting all records, none of the invented values is found in the database file and its journal, and an import from Health Connect does not start.
- **Q7** A panic in Rust, an exception in Kotlin and an error in the page each leave one entry without the invented message text, and the app starts again.
- **Q8** Every pair in `FIELD_ERRORS` has its texts, and removing one makes a test fail.
- **Q9** The Phase 1 app works with the new API: all tests of the matrix that existed before pass unchanged.
- **Q10** All limits, checks and hand tests above have a result in `validation.md`, or the words "not run" with the reason.
- **Q11** One record for each limit that the storage accepts is saved and restored with `leftOut` 0: an activity in 1970, 1999 and 2150, a run of 1,050 km, a title with a tab from another app, a source name of 5,000 characters with a line feed and a tab, 4,294,967,295 steps, a plan in 2150. A row that was damaged on purpose in the database is left out and counted, and the rest is restored.
- **Q12** Restore, then connect to a Health Connect that holds one unrelated session: nothing restored disappears. When it later delivers a restored ID and then leaves it out of a full reading, that one is deleted as in Phase 3.

## Only the owner can do

1. Decide whether the save dialog may also offer cloud places (B3).
2. Give the contact address, and name who answers it within which time. It becomes public.
3. Create and keep the release key, enter its fingerprint and that of Google Play in the Google Cloud project, and make the release ([release-signing.md](014-beta-readiness/release-signing.md)).
4. Deploy the API with `CONTACT_EMAIL`.
5. Have the policy and the terms read by a lawyer, and choose the countries (D12). Confirm D10, D11 and D13.
6. Create or use a Google Play account, which costs money once, accept its terms, enter the declarations and make the video.
7. The tests on real phones and watches: TalkBack, battery, Android 9 to 13, and the change of key.
8. Copy the server's backups to another place and approve a rehearsal on the server. The rehearsal here uses local services and invented data.

## Known limits

- A person who never saves a file loses all fitness records with the phone.
- The saved file can be read by everyone who has it, and by other apps that may read files.
- A file saved on the phone is lost with the phone until it is copied.
- Accuracy of single route points is not in the file.
- An imported workout that was restored and no longer exists in Health Connect stays until the person deletes it here.
- Control characters in names and notes, such as tabs, become spaces in the file.
- If Android ends the app while the file is being prepared, the work starts again.
- On Android 9 and 10, a native crash or a frozen app leaves no entry.
- A comment that the person wrote disappears from the export once the post is erased.
- The operator sees that a request for deletion arrives only by reading the mailbox.

## Documents to update after building

`IPC_CONTRACTS`, `DATABASE_SCHEMA` (0007), `API_DESIGN`, `PRIVACY_MODEL` (export, local deletion, problems, pages), `SECURITY_MODEL` (untrusted file, providers, library check), `TEST_STRATEGY`, `PRODUCTION_SERVER` (`CONTACT_EMAIL`, two commands, rehearsal), `ANDROID_INTEGRATION`, `ROADMAP` (D8, D9, R15), `FEATURE_CATALOG` (F15), `.env.example`, `README`.

## Sources

Read on 2026-12-25: Android [documents and files](https://developer.android.com/training/data-storage/shared/documents-files); Google Play [Data safety](https://support.google.com/googleplay/android-developer/answer/10787469), [account deletion](https://support.google.com/googleplay/android-developer/answer/13327111), [health apps declaration](https://support.google.com/googleplay/android-developer/answer/14738291), [foreground services](https://support.google.com/googleplay/android-developer/answer/13392821) and [testing before production](https://support.google.com/googleplay/android-developer/answer/14151465); [OSV](https://osv.dev) for the library versions.

From knowledge and to be confirmed while building: `EXTRA_LOCAL_ONLY` in the save dialog on every version, `getHistoricalProcessExitReasons`, Cloudflare's `email_off`, and the `filter` parameter of the sign-in service.
