# Phase 3: Health Connect and watch data

Covers F10 and F11 (`012-health-connect`). The owner asked on 2026-12-25 for all remaining phases to be built and was asleep while this was written. Open points were decided here with the documented recommendation; the owner can change any of them later. Android facts were checked on 2026-12-25 against the [official pages](#sources) and the pinned client library 1.1.0.

Phase 0 already reads sessions, keeps one token and finds overlaps (`crates/domain/src/health.rs`, `crates/mobile-core/src/health.rs`, `HealthReader.kt`). This phase corrects and completes that code. It adds no dependency, account, cost or server call.

## Decisions

| # | Decision | Reason |
|---|---|---|
| H1 | Read only. Nothing is written to Health Connect | PRIVACY_MODEL. No document asks for writing |
| H2 | Four read permissions: exercise, distance, heart rate, steps. No history, background or route permission | PRODUCT_REQUIREMENTS names these four; ANDROID_INTEGRATION rules out the others |
| H3 | Import runs only while the app is open: when it comes to the front, at most every 15 minutes, and when the person taps | Android refuses reading in the background without one more permission. The screen says so |
| H4 | One changes token, for sessions. Every import also reads the sessions of the last 7 days again | A watch app may write distance and heart rate after the session, and that does not change the session. Tokens for heart rate would return thousands of records. This replaces "a token for each data type" in ANDROID_INTEGRATION |
| H5 | A missing or expired token, or a newly allowed type, reads all 30 days again. It never starts at the last import | A watch can deliver an old session late. Android always allows the last 30 days |
| H6 | Steps are Health Connect's own daily totals. Only days are stored, no single step records | Adding up apps would count twice. Limit: Health Connect leaves out apps outside its priority list, so the app shows the number that Health Connect shows |
| H7 | No daily distance | Distance per session meets the requirement. A second distance would not agree with session totals |
| H8 | The connection belongs to the account, the Android permission to the phone | A second account on the phone must not import without its own choice |
| H9 | Disconnecting stops reading but does not withdraw the Android permission. The app says so and opens the Health Connect page | `revokeAllPermissions` takes effect only after an app restart on newer Android; Google recommends offering the settings page |
| H10 | Deleting imported data also disconnects | Otherwise the next import would bring it back |
| H11 | A session that the person deletes in FitnessCircle stays deleted. Its ID is kept without values | Otherwise a repeated reading brings it back |
| H12 | Two sessions recorded in FitnessCircle are never merged automatically | The person made both. Phase 2 already added this condition (Q15 there) |
| H13 | Merging links two sessions and hides one from totals. No values are copied | Can be undone without loss, and each value keeps its source |
| H14 | `payload_json` is dropped | It repeats values already in the session. Less health data stored |
| H15 | Duration of an imported session is end minus start | Pauses are not written in one way by all apps |
| H16 | No progress channel. The first import shows a waiting text | At most 30 days of sessions. Replaces the proposal in IPC_CONTRACTS |

## Migration `0005_health_connect.sql`

The migrations run in the order 0004 (Phase 2), 0005, 0006 (Phase 4). All six were run in SQLite 3.54, with one imported session present since 0003. Phase 2 owns 0004, which leaves these two old tables alone.

```sql
-- Health Connect (F10, F11). Imported sessions stay in activity_sessions; this table remembers where they came from.
CREATE TABLE imported_new (
  external_id TEXT PRIMARY KEY,
  record_type TEXT NOT NULL CHECK (record_type = 'EXERCISE'),
  source_package TEXT NOT NULL,
  source_name TEXT,
  source_device TEXT,
  source_device_kind TEXT CHECK (source_device_kind IN ('WATCH','PHONE','OTHER')),
  -- NULL: the person deleted the session here, so a later import must not bring it back.
  session_id TEXT UNIQUE REFERENCES activity_sessions(id) ON DELETE SET NULL,
  start_ms INTEGER NOT NULL,
  end_ms INTEGER NOT NULL,
  external_modified_ms INTEGER NOT NULL,
  imported_at_ms INTEGER NOT NULL,
  -- Set when the source deleted a session that has the person's notes.
  removed_at_source_ms INTEGER
);
INSERT INTO imported_new (external_id, record_type, source_package, source_device, session_id, start_ms, end_ms,
    external_modified_ms, imported_at_ms)
  SELECT external_id, record_type, source_package, source_device, session_id, start_ms, end_ms,
    external_modified_ms, imported_at_ms
  FROM imported_health_records WHERE record_type = 'EXERCISE' AND session_id IS NOT NULL;
DROP TABLE imported_health_records;
ALTER TABLE imported_new RENAME TO imported_health_records;
CREATE INDEX imported_by_time ON imported_health_records (record_type, start_ms);

-- One row for each account. The permission belongs to the phone, the connection to the account.
CREATE TABLE health_connection (
  id INTEGER PRIMARY KEY CHECK (id = 1),
  connected INTEGER NOT NULL DEFAULT 0 CHECK (connected IN (0,1)),
  -- Data types allowed at the last complete reading of sessions, sorted and joined with commas.
  read_types TEXT NOT NULL DEFAULT '',
  changes_token TEXT,
  last_attempt_ms INTEGER,
  last_success_ms INTEGER,
  last_failed INTEGER NOT NULL DEFAULT 0 CHECK (last_failed IN (0,1))
);
-- Without read_types and token, the next import reads all 30 days again and matches by external ID.
INSERT INTO health_connection (id, connected, last_success_ms)
  SELECT 1, MAX(last_success_ms) IS NOT NULL, MAX(last_success_ms) FROM health_sync_state;
DROP TABLE health_sync_state;

CREATE TABLE daily_steps (
  local_date TEXT PRIMARY KEY,
  steps INTEGER NOT NULL CHECK (steps >= 0),
  updated_at_ms INTEGER NOT NULL
);
```

`ON DELETE SET NULL` makes H11 work for every way of deleting a session, without extra code. `activity_delete` of Phase 2 must therefore delete the row and not only mark it. The statistics rule does not change (`COMPLETED` and `superseded_by IS NULL`), so summaries and goals of Phase 2 include imports by themselves.

## Types in `crates/contracts/src/lib.rs`

All derive and rename like their neighbors; requests have `deny_unknown_fields`. `HealthAvailability`, `HealthDataType`, `HealthPermissionRequest`, `SyncResult` and `ActivityDto` stay.

```rust
/// SCREAMING_SNAKE_CASE
pub enum HealthLink { NotConnected, NeedsPermission, Connected }
pub enum DeviceKind { Watch, Phone, Other }
pub enum OverlapChoice { Separate, Merge }

pub struct HealthStatus {                 // replaces the Phase 0 type
    pub availability: HealthAvailability,
    pub link: HealthLink,
    pub granted: Vec<HealthDataType>,
    pub last_sync_ms: Option<i64>,        // last complete import
    pub last_sync_failed: bool,
    pub imported_sessions: u32,           // still on this phone, also after disconnecting
    pub imported_step_days: u32,
    pub sources: Vec<HealthSourceApp>,    // newest first, at most 10
}
pub struct HealthSourceApp {
    pub name: String,                     // app name, else package name
    pub device: Option<String>,           // from its newest session
    pub device_kind: Option<DeviceKind>,
    pub sessions: u32,
    pub last_started_at_ms: i64,
}
pub struct HealthSyncRequest { pub automatic: bool }
pub struct HealthDisconnectRequest { pub delete_imported: bool }
pub struct HealthStepsRequest { pub from_date: String, pub to_date: String }
pub struct DailySteps { pub local_date: String, pub steps: u32 }

pub struct ActivityOriginRequest { pub activity_id: Uuid }
pub struct ActivityOrigin {
    pub imported: Option<ImportedFrom>,   // null only when the source is not HEALTH_CONNECT
    pub same: Vec<OverlapItem>,           // by start time
}
pub struct ImportedFrom {
    pub app: String,
    pub device: Option<String>,
    pub device_kind: Option<DeviceKind>,
    pub imported_at_ms: i64,
    pub removed_at_source: bool,
}
pub struct OverlapItem {
    pub activity: ActivityDto,
    pub merged: bool,                     // false: kept apart by the person
    pub counted: bool,                    // this one is in the totals
}
pub struct OverlapRequest { pub activity_id: Uuid, pub other_id: Uuid, pub choice: OverlapChoice }
```

`ActivityDto.source_app` becomes `COALESCE(source_name, source_package)`, and "Health Connect" for a `HEALTH_CONNECT` session without a row.

**Session without a row.** Phase 0 deleted the import row when the source deleted a session with notes, and kept the session. For such a session `ActivityOrigin.imported` has `app` "Health Connect", no device, `imported_at_ms` = `created_at_ms` and `removed_at_source` = true. It counts in `imported_sessions`, but not in `sources`.

`can_delete` of Phase 2's `ActivityDetail` is now always true. `activity_delete` no longer answers `source`/`imported`, and the text for it goes away. Editing keeps its one error from Phase 2, `source`/`locked`.

## Commands

Each needs a signed-in account; a stored session without a connection counts. None calls the server.

| Command | Request to response | Rule |
|---|---|---|
| `health_status` | none to `HealthStatus` | Reads permissions each time |
| `health_request_permissions` | `HealthPermissionRequest` to `HealthStatus` | Asks Android only for the missing types; none missing opens no sheet. Then connects if exercise or steps is allowed. Otherwise the connection stays as it was |
| `health_sync` | `HealthSyncRequest` to `SyncResult` or `null` | See [Import](#import) |
| `health_disconnect` | `HealthDisconnectRequest` to `HealthStatus` | Works also when already disconnected, to delete later |
| `health_open` | none to none | Opens the store page when `UPDATE_REQUIRED`, else the permission page of Health Connect |
| `health_steps` | `HealthStepsRequest` to `DailySteps[]` | Newest first, only days with a value. At most 366 days, else `VALIDATION` `toDate`/`tooLong` |
| `activity_origin` | `ActivityOriginRequest` to `ActivityOrigin` | `NOT_FOUND` when missing |
| `overlap_resolve` | `OverlapRequest` to `ActivityOrigin` of `activity_id` | See [Overlap](#overlap) |

| Error | Field and reason | When |
|---|---|---|
| `CONFLICT` | `healthConnect`/`notConnected` | A tapped import without a connection |
| `CONFLICT` | `healthConnect`/`running` | A tapped import while another runs |
| `CONFLICT` | `source`/`locked` | From Phase 2: `activity_update` of an imported session changes anything but its notes. `activity_delete` is allowed |
| `PERMISSION_DENIED` | none | Neither exercise nor steps is allowed |
| `CAPABILITY_UNAVAILABLE` | `healthConnect`/`unavailable` | Health Connect is missing or outdated |
| `CAPABILITY_UNAVAILABLE` | `healthConnect`/`noStore` | No app can open the store page |
| `VALIDATION` | `otherId`/`notSame` | The two sessions do not meet the overlap rule, or are not linked for `SEPARATE` |

## Rust to Kotlin

Every answer with sessions or steps names the types that were allowed **for that reading**.

| Plugin command | Request | Response |
|---|---|---|
| `healthState`, `healthRequestPermissions`, `healthNewToken` | as now | as now, with `STEPS` among the types |
| `healthRange` | `fromMs`, `toMs`, `page` | `granted`, `records`, `nextPage` |
| `healthChanges` | `token` | `expired`, `granted`, `upserted`, `deleted`, `nextToken`, `hasMore` |
| `healthSteps` (new) | `days`: 30 | `granted`, `fromDate`, `toDate`, `days: [{localDate, steps}]` |
| `healthOpen` (new) | none | none, or `UNAVAILABLE` |

A record gains `sourceName: string or null` and `deviceKind: "WATCH", "PHONE", "OTHER" or null`. `ExternalExercise` gets `source_name: Option<String>` and `source_device_kind: Option<String>` (serde name `deviceKind`).

```rust
#[async_trait]
pub trait HealthSource: Send + Sync {
    async fn granted(&self) -> Result<BTreeSet<HealthType>, HealthError>;   // HealthType: new enum in domain::health
    async fn new_token(&self) -> Result<String, HealthError>;
    async fn range(&self, from_ms: i64, to_ms: i64, page: Option<String>) -> Result<RangePage, HealthError>;
    async fn changes(&self, token: &str) -> Result<Changes, HealthError>;
    async fn steps(&self, days: u32) -> Result<StepDays, HealthError>;
}
// RangePage and Changes::Page gain `granted: BTreeSet<HealthType>`.
pub struct StepDays { pub granted: BTreeSet<HealthType>, pub from_date: String, pub to_date: String, pub days: Vec<(String, u32)> }
```

Kotlin rules:

- `isNullOrEmpty` ends paging everywhere. Older Health Connect versions answer `""` after the last page, and today's code would then read the first page again without end.
- `IllegalArgumentException` from `getChanges` is answered as `expired: true`, because the token is no longer usable.
- Device kind: `TYPE_WATCH` and `TYPE_FITNESS_BAND` give `WATCH`, `TYPE_PHONE` gives `PHONE`, `TYPE_UNKNOWN` or no device gives `null`, the rest `OTHER`.
- App name: `PackageManager` label, `null` when not visible. The manifest `<queries>` gains the intents `androidx.health.ACTION_SHOW_PERMISSIONS_RATIONALE` and `android.intent.action.VIEW_PERMISSION_USAGE` with category `android.intent.category.HEALTH_PERMISSIONS`. `QUERY_ALL_PACKAGES` is not used.
- Steps: `aggregateGroupByPeriod` of `StepsRecord.COUNT_TOTAL`, `Period.ofDays(1)`, `LocalDateTime` from midnight 29 days ago to midnight tomorrow, no app filter. A day without a value is left out, never sent as 0.
- `healthOpen`, when available: `android.health.connect.action.MANAGE_HEALTH_PERMISSIONS` with `Intent.EXTRA_PACKAGE_NAME` on Android 14 and later, else `HealthConnectClient.getHealthConnectSettingsAction()`; also use the second when the first fails. When an update is required: `market://details?id=com.google.android.apps.healthdata&url=healthconnect%3A%2F%2Fonboarding` with package `com.android.vending`.
- Manifest: add `android.permission.health.READ_STEPS`. Change both rationale texts to name steps, "read only", "stays on this phone" and "never sent to a server".
- Logs name the error class only.

## Import

`health::sync(storage, source, now_ms, automatic)` in `crates/mobile-core/src/health.rs`.

| Constant | Value |
|---|---|
| `HISTORY_DAYS` | 30 |
| `RECENT_DAYS` | 7 |
| `AUTOMATIC_GAP_MS` | 15 minutes |
| `EDGE_MS` | 24 hours |

1. One import at a time in the process. Not connected, already running, or (automatic) less than 15 minutes after `last_attempt_ms`: `null` when automatic. A tap answers with the conflicts above and ignores the 15 minutes. A `last_attempt_ms` in the future counts as due.
2. Save `last_attempt_ms`. Read `granted`. Without exercise, set `changes_token` to `NULL` and `read_types` to `''`. Without exercise and steps: `PERMISSION_DENIED`.
3. **Sessions**, if exercise is allowed:
   - With a token, and no type in `granted` that is missing in `read_types`: apply all changes, each page and its next token in one transaction. Then read the last 7 days and apply them without looking for deletions.
   - Otherwise a **full reading**: take a new token first, read 30 days, then apply everything and save the token in one transaction. `Expired` leads here too.
4. **Steps**, if allowed: in one transaction, save each day and delete stored days between `fromDate` and `toDate` that are missing in the answer. An answer without any day deletes nothing, as with sessions: an emptied or new Health Connect looks the same.
5. Save `read_types` (exercise, distance and heart rate only) after sessions, and `last_success_ms` with `last_failed = 0` at the end. Any error sets `last_failed = 1`. What was already saved stays, and repeating is harmless.
6. Every writing transaction first checks `connected = 1`. If not, it changes nothing and the answer is `null`, so disconnecting stops a running import.

`PERMISSION_DENIED` from a reading while `granted` still has the type means that the app left the front. The app shell reads the state again and reports `HealthError::Failed`, not a withdrawn permission. The next opening tries again.

**One record**, by external ID:

| Known row | What happens | Counted as |
|---|---|---|
| None, and the values are valid | Add session and row | added |
| None, and `Activity::new` refuses it, or it ends more than 24 hours in the future | Nothing | skipped |
| `session_id` is `NULL` | Nothing (H11) | unchanged |
| Older `modified_ms` than stored | Nothing | unchanged |
| Otherwise | Keep the stored distance or heart rate if that type is not in the answer's `granted`. Keep the stored app name if the new one is `null`. If any value differs, save and place it again. Clear `removed_at_source_ms` | updated, or unchanged when nothing differs |

A missing value of an allowed type becomes "not available". Withdrawing a permission therefore never erases values that were already imported.

**Deleted at the source**: a deletion change, or, in a full reading only, a known session that is missing, started more than 24 hours after the beginning of the period, and before the reading began. A full reading that returns no session at all deletes nothing, because an emptied or new Health Connect looks the same. Without notes, the session and its row are deleted. With notes, the session stays in history and totals, and `removed_at_source_ms` is set.

**Disconnect**: set `connected = 0`, `changes_token = NULL`, `read_types = ''`. With `delete_imported`: also delete all sessions with source `HEALTH_CONNECT`, including their notes, all rows of `imported_health_records` and `daily_steps`, and `last_success_ms`, all in one transaction; then `empty_journal`. A session of one's own that was merged into an imported one counts again.

## Overlap

`is_same_activity` keeps its rule: same type or one is `OTHER`, and shared time of at least 50% of the shorter session. At least one of the two is imported (H12, since Phase 2). `replaces` stays: own session, then more of distance and heart rate, then the one that was there first.

`overlap::resolve(connection, id)` in the new file `crates/mobile-core/src/overlap.rs` runs in the same transaction after a session is imported or changed, and after one's own session is completed or changed: `activity_create`, `activity_update`, finishing a timer, a gym session or a run, and saving an interrupted run.

1. `S` is the session and all sessions with `superseded_by` equal to it. Clear these links, except on rows with `overlap_reviewed = 1`.
2. For each unreviewed session in `S`, by `created_at_ms` then ID: compare with counted, completed sessions, leaving out unreviewed ones of `S` that have not had their turn. A **reviewed** one takes part only if the session at its turn is imported, and then always wins, because its own state is fixed; with several, `replaces` chooses, then the earliest `created_at_ms`. If one wins against it, link it to that one. Otherwise link every match to it, and also everything that was linked to those matches.
3. After a deletion, run step 2 for the sessions that were linked to the deleted one. Collect them before deleting.

A link always points to a counted session, never to a linked one.

**Person's choice** (`overlap_resolve`):

- `SEPARATE`: the two must be linked. Remove that link and set `overlap_reviewed = 1` on both. Both count.
- `MERGE`: the two must meet `is_same_activity` and both count now. `replaces` chooses the winner, and sessions linked to the loser move to it. Set `overlap_reviewed = 1` on both.
- Later imports never change a reviewed session's link. A third import of the same workout still finds a reviewed counted session and is linked to it, so it is not counted again. Example: own run A, imports I and J linked to A. After separating A and I, both count, and J stays uncounted when J, A or I changes later.
- An own session is never hidden by a reviewed import. If one is recorded or changed after such a choice, both count until the person merges them.

`ActivityOrigin.same` lists sessions linked directly with this one, in either direction (`merged: true`), and counted sessions that meet `is_same_activity` with it (`merged: false`).

## Screens

The route `health` exists since Phase 2 and is reached from the Activity tab; an entry in Settings, "Your data", is added. `features/activity/{Health,HealthScreen}.svelte` are deleted, and `Shell.svelte` uses the new `features/health/HealthScreen.svelte`.

| State of `HealthScreen` | Shows |
|---|---|
| Loading, failed | `Loading`; `ErrorBox` with retry |
| `UNAVAILABLE` | "Not available on this phone". Everything else works |
| `UPDATE_REQUIRED` | Text and "Get Health Connect". Reads the state again when the app comes back to the front |
| `NOT_CONNECTED` | The four types with purpose, "stays on this phone", then "Connect" |
| Connect ended without a permission | "Nothing was allowed", and "Open Health Connect". After two refusals Android no longer shows its question, so this button is always offered here |
| `NEEDS_PERMISSION` | "Permission is off. Nothing new is imported." with "Allow again" and "Open Health Connect" |
| `CONNECTED` | Each type with "On" or "Off"; "Allow more" when one is off. Last import, "Import now", sources, steps of the last 7 days |
| Exercise off, distance or heart rate on, any connection | "Distance and heart rate are only read for workouts. Allow Exercise too." |
| Importing | "Importing. Keep the app open." Buttons wait |
| `lastSyncFailed` | "The last import did not finish. It tries again when you open the app." |
| Imported data exists, any state | "Disconnect" (only when connected) and "Delete imported data" |

"Disconnect" asks with two choices: "Keep imported data" and "Delete imported data". Deleting is confirmed in words with the number of sessions, says that notes on them go too, and that data in Health Connect and in the watch's app stays. It works in every availability state.

`apps/mobile/src/lib/health.svelte.ts` holds the status and calls `health_sync` with `automatic: true` after sign-in and whenever `document.visibilityState` becomes `visible`. After a successful "Connect" or "Allow more" the screen calls it with `automatic: false`. The store runs one import at a time in the page: while the screen waits for the answer of `health_request_permissions`, the visibility handler does nothing, and a tapped import waits for a running one and then starts. So closing Android's sheet cannot end in `running`; that conflict is only a safeguard in the core. Errors of automatic imports are not shown as errors; the screen shows `lastSyncFailed`. After an answer other than `null` it raises `health.version`, and lists that show activities load again.

`ActivityOrigin.svelte` takes `activityId` and `changed`. The activity detail screen of Phase 2 mounts it. It shows app, device, "Watch", time of import, "Deleted in the other app. Kept because you added notes.", and for each related session its app, times, distance and heart rate, whether it is counted, and "Count separately" or "Count as one". One's own session without related ones shows nothing. Deleting an imported session asks with `origin.delete.text` besides the usual question. A list row shows the app name for imported sessions and "Not counted twice" for linked ones.

### Texts, in the new file `lib/i18n/health.ts`

| Key | English | Vietnamese |
|---|---|---|
| `health.title` | Health Connect | Health Connect |
| `health.intro` | See workouts and steps from your watch and other apps. FitnessCircle only reads them. They stay on this phone. | Xem buổi tập và số bước từ đồng hồ và ứng dụng khác. FitnessCircle chỉ đọc. Dữ liệu chỉ nằm trên điện thoại này. |
| `health.watch` | For a watch: turn on Health Connect in the watch's own app first. | Nếu dùng đồng hồ: hãy bật Health Connect trong ứng dụng của đồng hồ trước. |
| `health.purpose.EXERCISE` | Exercise: to add your workouts from other apps to your history. | Buổi tập: để thêm buổi tập từ ứng dụng khác vào lịch sử. |
| `health.purpose.DISTANCE` | Distance: to show how far you went in each workout. | Quãng đường: để hiện quãng đường của từng buổi tập. |
| `health.purpose.HEART_RATE` | Heart rate: to show the average in each workout. | Nhịp tim: để hiện nhịp tim trung bình của từng buổi tập. |
| `health.purpose.STEPS` | Steps: to show your steps for each day. Your phone may start counting steps for Health Connect. | Số bước: để hiện số bước mỗi ngày. Điện thoại có thể bắt đầu đếm bước cho Health Connect. |
| `health.connect` | Connect | Kết nối |
| `health.more` | Allow more | Cho phép thêm |
| `health.again` | Allow again | Cho phép lại |
| `health.open` | Open Health Connect | Mở Health Connect |
| `health.get` | Get Health Connect | Tải Health Connect |
| `health.UNAVAILABLE` | Health Connect is not available on this phone. You can still add workouts yourself. | Điện thoại này không có Health Connect. Bạn vẫn có thể tự thêm buổi tập. |
| `health.UPDATE_REQUIRED` | Health Connect must be installed or updated. This needs internet once. | Cần cài hoặc cập nhật Health Connect. Việc này cần internet một lần. |
| `health.nothing` | Nothing was allowed. If Android no longer asks, turn it on in Health Connect. | Chưa có quyền nào. Nếu Android không hỏi nữa, hãy bật trong Health Connect. |
| `health.NEEDS_PERMISSION` | Permission is off. Nothing new is imported. | Quyền đã tắt. Không nhập thêm dữ liệu mới. |
| `health.needsExercise` | Distance and heart rate are only read for workouts. Allow Exercise too. | Quãng đường và nhịp tim chỉ được đọc theo buổi tập. Hãy cho phép cả Buổi tập. |
| `health.on`, `health.off` | On; Off | Bật; Tắt |
| `health.sync` | Import now | Nhập ngay |
| `health.syncing` | Importing. Keep the app open. | Đang nhập. Hãy giữ ứng dụng mở. |
| `health.last` | Last import: {time} | Lần nhập gần nhất: {time} |
| `health.never` | Not imported yet | Chưa nhập lần nào |
| `health.failed` | The last import did not finish. It tries again when you open the app. | Lần nhập trước chưa xong. Ứng dụng sẽ thử lại khi bạn mở. |
| `health.when` | New data is imported when you open the app, from the last 30 days. | Dữ liệu mới được nhập khi bạn mở ứng dụng, trong 30 ngày gần nhất. |
| `health.result` | Added {added}, updated {updated}, removed {removed} | Thêm {added}, cập nhật {updated}, xóa {removed} |
| `health.skipped` | {skipped} could not be read | {skipped} mục không đọc được |
| `health.sources` | Where it comes from | Nguồn dữ liệu |
| `health.sources.none` | No workouts found yet. Check that your watch's app shares with Health Connect. | Chưa thấy buổi tập nào. Hãy kiểm tra ứng dụng đồng hồ đã chia sẻ với Health Connect. |
| `health.steps` | Steps | Số bước |
| `health.steps.note` | These are Health Connect's own totals. | Đây là tổng do Health Connect tính. |
| `health.steps.none` | Not available | Chưa có |
| `health.disconnect` | Disconnect | Ngắt kết nối |
| `health.disconnect.text` | FitnessCircle stops reading. The permission stays on until you turn it off in Health Connect. | FitnessCircle ngừng đọc. Quyền vẫn bật cho đến khi bạn tắt trong Health Connect. |
| `health.keep` | Keep imported data | Giữ dữ liệu đã nhập |
| `health.delete` | Delete imported data | Xóa dữ liệu đã nhập |
| `health.delete.text` | {sessions} imported workouts, notes on them and imported steps are deleted from this phone. FitnessCircle also disconnects. Data in Health Connect and other apps stays. This cannot be undone. | {sessions} buổi tập đã nhập, ghi chú của chúng và số bước đã nhập sẽ bị xóa khỏi điện thoại này. FitnessCircle cũng ngắt kết nối. Dữ liệu trong Health Connect và ứng dụng khác vẫn còn. Không thể hoàn tác. |
| `origin.from` | From {app} | Từ {app} |
| `origin.WATCH`, `origin.PHONE`, `origin.OTHER` | Watch; Phone; Other device | Đồng hồ; Điện thoại; Thiết bị khác |
| `origin.imported` | Imported {time} | Nhập lúc {time} |
| `origin.removed` | Deleted in the other app. Kept because you added notes. | Đã bị xóa ở ứng dụng kia. Được giữ vì bạn có ghi chú. |
| `origin.delete.text` | It is deleted only here. It stays in the app it came from, and later imports do not bring it back. | Buổi này chỉ bị xóa ở đây. Nó vẫn còn trong ứng dụng gốc, và các lần nhập sau không đưa nó trở lại. |
| `origin.same` | Looks like the same workout | Có vẻ là cùng một buổi tập |
| `origin.counted` | Counted in totals | Được tính vào tổng |
| `origin.notCounted` | Not counted twice | Không tính hai lần |
| `origin.separate` | Count separately | Tính riêng |
| `origin.merge` | Count as one | Tính là một |
| `field.healthConnect.notConnected` | Connect Health Connect first. | Hãy kết nối Health Connect trước. |
| `field.healthConnect.running` | An import is already running. | Đang nhập dữ liệu rồi. |
| `field.healthConnect.unavailable` | Health Connect is not ready on this phone. | Health Connect chưa sẵn sàng trên điện thoại này. |
| `field.healthConnect.noStore` | The store could not be opened. Search for Health Connect in your app store. | Không mở được cửa hàng. Hãy tìm Health Connect trong cửa hàng ứng dụng. |
| `field.otherId.notSame` | These workouts do not overlap enough. | Hai buổi tập này không trùng nhau đủ nhiều. |

`health.EXERCISE`, `health.STEPS`, `health.DISTANCE` and `health.HEART_RATE` move here from `activity.ts`; its other `health.` keys are removed, and so is `source.imported` in `fields.ts`.

## Files and owners

Work starts after the code of Phase 2 is merged. The first row is done first; then the other three can work at the same time.

| Part | Files |
|---|---|
| Fixed first | `crates/contracts/src/{lib,typescript}.rs`, generated `bindings.ts`, `crates/domain/src/health.rs`, `crates/mobile-core/migrations/0005_health_connect.sql`, the `HealthSource` trait and its types |
| Core | `crates/mobile-core/src/{health,overlap,activities,error}.rs`, `storage/activities.rs`, the call sites of `overlap::resolve`, `crates/mobile-core/tests/{health_import,health_connection,overlap}.rs` |
| Kotlin and shell | `plugins/android-platform/**`, `apps/mobile/src-tauri/src/{health_commands,health_source,lib}.rs`, `build.rs`, `capabilities/` |
| Screens | `apps/mobile/src/features/health/**`, `src/lib/health.svelte.ts`, `src/lib/i18n/{health,activity,fields,state.svelte}.ts`, `src/lib/router.svelte.ts`, `Shell.svelte`, `Settings.svelte`, `features/activity/**`, `src/test/app.ts` |

`overlap_resolve` and `activity_origin` are core functions `overlap::choose` and `overlap::origin`; the shell only passes them on. If the merged Phase 2 names a file or function differently, keep its name and this design's behavior.

## Privacy

- Health values go neither to the server, to logs nor to notifications. The API still has no field for them.
- Rows about deleted sessions keep ID, app, device and times, but no health values, until imported data is deleted.
- Signing out keeps imported data for the same account, as for all fitness records. Deleting the account deletes it with the database file.
- Imported heart rate, steps and source app are never offered for a shared summary (PRIVACY_MODEL).

## What stays unproven

| Point | Why |
|---|---|
| Any watch: Samsung, Garmin, Xiaomi, Amazfit, Fitbit, Pixel Watch | No watch is available. Tests use synthetic records with device kind `WATCH`. No watch may be called supported |
| Which values each watch app writes, and how late | The same. The 7 days and the 50% are starting values |
| Android 9 to 13 with the separate Health Connect app | Not tested so far; needs the app from the store. The paging correction follows the documentation only |
| Whether record IDs and the token survive an update from Android 13 to 14 | Not found in the documentation. New IDs would be imported as new and old ones removed, apart from sessions with notes |
| Steps when an app is missing in the priority list | Seen for distance in Phase 0. The person can change the list in Health Connect |
| Number of readings allowed by Health Connect | Google names limits without numbers. Reaching one ends the import as failed, and it tries again later |

## Only the owner can do

- Connect a real watch and record the result in `DEVICE_COMPATIBILITY.md`.
- Allow the permissions on the owner's own phone. No tool may read the owner's real health data for a test.
- Before a Play release: declare the four health data types and publish a privacy policy. The text in the app must match it.
- Try a phone with Android 9 to 13, or allow a store sign-in on such an emulator.

## Documents to update after building

ANDROID_INTEGRATION (H4, steps, permissions), DATABASE_SCHEMA (0005; `daily_steps` replaces `daily_health_totals`), IPC_CONTRACTS, PRIVACY_MODEL (user controls), TEST_STRATEGY (E9, E10), FEATURE_CATALOG, ROADMAP.

## Sources

Checked on 2026-12-25: [set up](https://developer.android.com/health-and-fitness/health-connect/get-started), [synchronize](https://developer.android.com/health-and-fitness/health-connect/sync-data), [read](https://developer.android.com/health-and-fitness/health-connect/read-data), [totals](https://developer.android.com/health-and-fitness/health-connect/aggregate-data), [permission screens](https://developer.android.com/health-and-fitness/health-connect/ui/permissions), [limits](https://developer.android.com/health-and-fitness/health-connect/rate-limiting), [HealthConnectManager](https://developer.android.com/reference/android/health/connect/HealthConnectManager) and [releases](https://developer.android.com/jetpack/androidx/releases/health-connect). Client 1.1.0 is still the newest stable version; 1.2.0 is at alpha06, so the pin stays.
