# Phase 4: running tracker, shared design

On 2026-12-25 the owner asked to build all remaining phases without stopping for questions. That is taken as approval to build Phase 4. The owner has not reviewed this text line by line and can change any decision later. The specification is in [013-running-tracker](013-running-tracker/spec.md). Where they differ, this file wins.

F12 turns the Phase 0 trial into a feature. `RecordingService.kt`, `runs.rs` and `domain/fitness/recorder.rs` stay and are extended. Nothing in this phase uses the network, a new dependency, an account or an outside service.

**Expected from earlier phases.** [Phase 2](phase-2-design.md) (migration 0004) gives the Activity tab, `activity-view`, totals and goals. [Phase 3](phase-3-design.md) (migration 0005) gives the overlap rule and the choice between two records. This text follows both designs as they were on 2026-12-25. Every place that depends on them is listed under [Joins with Phases 2 and 3](#joins-with-phases-2-and-3).

## Decisions

| # | Decision | Reason |
|---|---|---|
| T1 | Only `RUNNING` is recorded. No walking or cycling mode | The speed limit, splits and goal are about runs. Limit: a walk recorded here counts as a run, because Phase 2 does not let the type of a measured activity be changed |
| T2 | No auto-pause | Standing still and walking slowly look alike with a weak signal, and a wrong pause loses real distance. Standing still already adds no distance. It can be reconsidered with the outdoor measurements |
| T3 | Route shape without map tiles (D6, as recommended). Rust turns the points into a drawing of 1000 by 1000 units. **The interface never receives a latitude or longitude** | No location reaches a map provider, and a fault in the page cannot leak a position |
| T4 | A run opens with everything within 200 m of its start and end left out of the drawing. One tap shows the whole route, another hides it. The choice is not remembered | A screenshot of the first view does not show where the person lives. The 200 m come from the privacy model |
| T5 | Splits are measured while recording and saved in their own table | They survive the deletion of the route |
| T6 | Time without GPS counts as running time but not for pace. Time during which nothing was recorded does not count at all. Both are shown | Nothing is invented, and pace is not made slower by a tunnel |
| T7 | The service holds a partial wake lock while recording, not while paused | The heartbeat uses a `Handler`, which waits while the processor sleeps. Without a GPS signal nothing else wakes it, and a tunnel would look like a stopped app. The permission `WAKE_LOCK` is granted at install |
| T8 | "Finish" is in the notification only while the run is paused | One wrong touch must not end a run |
| T9 | The notification counts time by itself (Android's chronometer) and is otherwise renewed at most every 10 seconds | The trial renewed it every second |
| T10 | Position every second without batching, as in the trial | Batching delivered nothing on the emulator. The owner's battery test decides whether this becomes 2 seconds |
| T11 | Battery guidance is text for each maker and a button to Android's app settings. The app does not ask to be exempt from battery optimization | That request needs a permission that Google Play restricts |
| T12 | The current state of a run is shown on every tab in a bar, also when the session has ended by itself | A run belongs to the open account, not to the session. Without the bar, a signed-out person could not finish it in the app |
| T13 | A run is paused by the core after 24 hours of active time and cannot be resumed | A forgotten run would empty the battery |
| T14 | Distances in kilometres only | The app has no other unit |
| T15 | No sharing of a run or route in this phase. Finishing opens the run, never the compose screen | Constitution. A summary shared through a post is another feature |
| T16 | No bulk deletion of routes | Deleting one route, one run or all local data (Phase 5) covers the need |

## Types and commands

Changes in `crates/contracts/src/lib.rs`, where `ActiveRun` already is, and new types in `crates/contracts/src/running.rs`. All get `Debug, Clone, PartialEq, Serialize, Deserialize, TS`, `camelCase`, and requests also `deny_unknown_fields`, like their neighbours. Enums are `SCREAMING_SNAKE_CASE`.

```rust
// lib.rs: replaces the struct of the trial
pub struct ActiveRun {
    pub session_id: Uuid,
    pub state: RunState,
    pub started_at_ms: i64,
    pub active_ms: i64,
    /// `null` until there was a usable position.
    pub distance_m: Option<f64>,
    /// Average over the time with a signal.
    pub pace_s_per_km: Option<u32>,
    /// Over about the last 30 seconds. `null` while standing, paused or without a signal.
    pub current_pace_s_per_km: Option<u32>,
    pub has_signal: bool,
    /// Nothing was recorded. Not part of `active_ms`.
    pub gap_ms: i64,
    /// Part of `active_ms` without a usable position.
    pub no_signal_ms: i64,
    pub last_split: Option<RunSplit>,
    pub saved_points: u32,
}

// running.rs
pub struct RunSplit {
    /// 1 for the first kilometre.
    pub position: u32,
    /// 1000, or less for the last one.
    pub distance_m: f64,
    pub active_ms: i64,
    pub pace_s_per_km: Option<u32>,
    /// GPS or recording was missing for a while.
    pub has_gap: bool,
}

/// Blocks a start until the person changes something in Android's settings, or for good.
pub enum RunProblem { NoGps, LocationOff }
/// Recording can start, but may stop or stay unseen.
pub enum RunWarning { ScreenOffStopsGps, BackgroundRestricted, NotificationsOff }
/// `OPPO` includes realme and OnePlus, `XIAOMI` includes Redmi and POCO, `HUAWEI` includes Honor.
pub enum PhoneMaker { Samsung, Xiaomi, Oppo, Vivo, Huawei, Other }

pub struct RunCheck {
    pub problem: Option<RunProblem>,
    /// Starting will show Android's question about the precise location.
    pub asks_permission: bool,
    pub warnings: Vec<RunWarning>,
    pub maker: PhoneMaker,
}

pub struct RunSummary {
    pub session_id: Uuid,
    pub title: Option<String>,
    pub started_at_ms: i64,
    pub ended_at_ms: i64,
    pub utc_offset_minutes: i32,
    pub active_ms: i64,
    pub distance_m: Option<f64>,
    pub pace_s_per_km: Option<u32>,
    /// False when another record of the same activity is counted instead.
    pub counted: bool,
}

/// What `ActivityDetail` of Phase 2 does not have.
pub struct RunDetail {
    pub gap_ms: i64,
    pub no_signal_ms: i64,
    pub splits: Vec<RunSplit>,
    pub route_deleted: bool,
}

pub struct RunRouteRequest { pub session_id: Uuid, pub whole: bool }
pub enum RouteState { Available, EndsOnly, TooShort, Deleted }
pub struct RunRoute { pub state: RouteState, pub shape: Option<RouteShape> }
/// Units of a square of 1000 by 1000, `[x, y]` with y downwards. Holds no coordinates of the earth.
pub struct RouteShape {
    /// One line for each part without a gap. Never connect two lines.
    pub lines: Vec<Vec<[f32; 2]>>,
    /// Only for the whole route.
    pub start: Option<[f32; 2]>,
    pub end: Option<[f32; 2]>,
}
```

| Command | Request | Response | State |
|---|---|---|---|
| `run_check` | none | `RunCheck` | New |
| `phone_page_open` | `PhonePageRequest` | none | From Phase 2. `PhonePage` in `fitness.rs` gets `Location`. Works without a session |
| `run_start` | `RunStartRequest` with a new last field `occurrence: Option<OccurrenceRef>` (the type is then no longer `Copy`) | `ActiveRun` | Changed |
| `run_pause`, `run_resume`, `run_finish`, `run_current` | unchanged | `ActiveRun` | Exist. An interrupted run uses `run_resume` and `run_finish` too |
| `run_discard` | `RunRequest` | `ActiveRun` | New |
| `run_recover` | | | Removed, with `RunRecoverRequest`, `RecoveryChoice` and `RunService::recover`. It was a second way to do the same |
| `run_list` | `PageRequest` | `Page<RunSummary>` | New. 20 at a time |
| `run_get` | `RunRequest` | `RunDetail` | New |
| `run_route` | `RunRouteRequest` | `RunRoute` | New |
| `run_delete_route` | `RunRequest` | `RunDetail` | New |
| `run_watch` | channel | `ActiveRun` or `null` | Exists |

`run_get`, `run_route` and `run_delete_route` answer `NOT_FOUND` unless the ID is a completed session with source `GPS`. `run_list`, `run_get`, `run_route` and `run_delete_route` need `core.signed_in()`. Commands about the open run use the open account, as now, so they work after a session ended by itself.

| Error | Field and reason | When |
|---|---|---|
| `CAPABILITY_UNAVAILABLE` | `gps`/`missing` | The phone has no GPS receiver |
| `PERMISSION_DENIED` | `location`/`denied` | Refused now. Asking again is possible |
| `PERMISSION_DENIED` | `location`/`blocked` | Android will not ask again |
| `PERMISSION_DENIED` | `location`/`approximate` | Only the approximate location was allowed |
| `CONFLICT` | `location`/`off` | Location is switched off on the phone |
| `CONFLICT` | `activity`/`open` | A run, timer or gym workout is open already. From Phase 2 |
| `CONFLICT` | `run`/`tooLong` | T13 |

## Migration `0006_running.sql`

```sql
-- Part of the active time without a usable position. gap_ms stays the time in which nothing was recorded.
ALTER TABLE running_sessions ADD COLUMN no_signal_ms INTEGER NOT NULL DEFAULT 0 CHECK (no_signal_ms >= 0);
-- Set when the person deleted the route and kept the run.
ALTER TABLE running_sessions ADD COLUMN route_deleted_at_ms INTEGER;

-- Measured while recording, so they stay when the route is deleted.
CREATE TABLE run_splits (
  session_id TEXT NOT NULL REFERENCES running_sessions(session_id) ON DELETE CASCADE,
  position INTEGER NOT NULL CHECK (position >= 1),
  distance_m REAL NOT NULL CHECK (distance_m > 0 AND distance_m <= 1000),
  active_ms INTEGER NOT NULL CHECK (active_ms >= 0),
  pace_s_per_km INTEGER CHECK (pace_s_per_km > 0),
  has_gap INTEGER NOT NULL CHECK (has_gap IN (0,1)),
  PRIMARY KEY (session_id, position)
) WITHOUT ROWID;

-- The trial kept the last position of a finished run in its saved state.
UPDATE running_sessions SET recorder_state = json_remove(recorder_state, '$.anchor')
WHERE json_valid(recorder_state)
  AND session_id IN (SELECT id FROM activity_sessions WHERE status = 'COMPLETED');
```

The statements were run in SQLite 3.54 on top of migrations 0001 to 0003 and the proposed 0004 and 0005 while this was written. They do not change `activity_sessions`.

## Rules

All numbers are starting values. Only `RecorderLimits` and the named constants hold them.

### Positions and distance (`recorder.rs`)

- G1. A position is usable with a known accuracy of at most 30 m, valid coordinates, a later time than the last usable one, and a speed of at most 12.5 m/s since the last saved point. Exists. New: the step is also at most 12.5 m/s times the time since the last usable position, plus the smallest step of G2. Otherwise a wrong position after a minute of standing could add 750 m, because the last saved point is a minute old.
- G2. Movement counts from `max(3 m, half of the worse accuracy of the two points)`. Smaller movement is `Stationary`: the signal is good, no point is saved and no distance is added.
- G3. After 5 positions in a row that are refused only for their speed, the fifth is saved as the first point of a new segment without distance. A wrong first point therefore costs seconds. With one position a second and up to 3 m/s, an error of 100 m or more is never counted; a smaller one can be accepted before the fifth refusal and then adds at most its own length, once. Any other usable position sets the count back to 0. The new segment marks the current split with `has_gap`.
- G4. A signal gap is more than 30 s between two usable positions, or between a start or resume and the first one, or between the last one and a pause or finish. It adds its whole length to `no_signal_ms`, marks the current split with `has_gap`, and starts a new segment if there was a point before. It adds no distance. Shorter gaps change nothing.
- G5. Lost time, only while the state is `RECORDING`: when the monotonic clock is more than 60 s after the last saved moment (`max_silence_ms`), nobody was recording. Every method that moves the clock (`add`, `heartbeat`, `pause`, `finish`) first ends the active time at the last saved moment, adds the difference to `gap_ms`, starts a new segment and marks the split. The state stays `RECORDING`, because the service has just proved that it is alive again. `active_ms(mono)` stops at the last saved moment while the silence lasts. Finishing a **paused** run ends it at the moment of the pause, as with the timer of Phase 2: `finish` from `PAUSED` moves no clock, adds no gap and marks nothing.
- G6. An interrupted run keeps its rule from the trial: active time ends at the last saved moment, and `gap_ms` grows by the wall clock on resume, because the monotonic clock restarts with the phone. A clock that was set back adds 0. Resuming marks the split.
- G7. `finish` removes `anchor` from the state, so that no position stays outside `route_points`.
- G8. `distance_m` is `None` until the first usable position, and never becomes `None` again after that.

### Pace

- G9. Average pace: `(active_ms - no_signal_ms) / distance`, from 50 m on. While a gap of more than 30 s is still open, its length so far is left out too. `average_pace_s_per_km` stays the only formula, and everything that shows the pace of a finished run gives it `active_ms - no_signal_ms`.
- G10. Current pace: the recorder keeps time and distance of the points saved in the last 30 s. Pace is the time from the oldest of them to the last usable position, divided by the distance in between, rounded to 5 s. It is `None` below 15 s or 20 m, after a pause, resume, gap or lost time, and without a recent signal. The list is not saved (`#[serde(skip)]`).

### Splits

- G11. A split ends when the distance passes a full kilometre. Its time is taken in proportion between the two saved points around it. A step can never pass two kilometres, because 30 s at 12.5 m/s are 375 m.
- G12. `finish` closes the rest as the last split if its distance is above 0. A run without distance has no splits.
- G13. A split's `active_ms` includes time without a signal, its pace does not (G9). `has_gap` is set by G3, G4, G5 and G6.
- G14. For every finished run with distance, the splits add up to its distance (within 0.01 m) and its active time (within 1 ms for each split). The only exception: a run that ends exactly on a full kilometre has no last split, so the time spent standing after it is in the total alone. Runs without split data (below) are not covered.

The recorder hands over closed splits with `take_splits(&mut self) -> Vec<Split>`. `SampleOutcome` does not change. `RunService` calls it after each batch and command, and saves them in the same transaction as points and totals. The last split stays in the saved state for `last_split`.

**Old saved states.** A run left open by an older version must still load. New fields of `RunRecorder` get `#[serde(default)]`, and `RecorderLimits` gets `#[serde(default)]` on the struct. The position inside the current split is an `Option`: `None` means that splits were not measured. `start` sets it; a loaded state without it keeps `None`, and such a run gets no splits to its end, because its first kilometres cannot be known.

### Run service (`runs.rs`)

- G15. `start` answers `activity`/`open` when a run, timer or gym workout is open. The unique index decides. With an `occurrence` it writes `schedule_id` and `occurrence_date` and takes the plan's title, through the same function in `plans.rs` as `timer_start`: an unknown occurrence is `NOT_FOUND`, and a "skip" is removed.
- G16. After a batch, a run with at least 24 h of active time (`MAX_RUN_ACTIVE_MS`) is paused. `resume` then answers `run`/`tooLong`.
- G17. `Finish`, from the app or the notification and also for an interrupted run, calls `overlap::resolve` of Phase 3 in the same transaction, after the totals and splits are saved.
- G18. `Discard` works for a recording, paused or interrupted run and deletes the session with everything below it. Discarding and `run_delete_route` call `empty_journal`.
- G19. `needs_service()` is true while the state is `RECORDING` and the last saved moment is more than 60 s ago.

### Reading runs (`running.rs`, new file in `mobile-core`)

- G20. `run_list`: sessions with source `GPS` and status `COMPLETED`, newest first by (`started_at_ms`, `id`), with the cursor format of `list_activities`. A bad cursor is `cursor`/`invalid`.
- G21. `run_delete_route`: in one transaction, delete the rows of `route_points` and set `route_deleted_at_ms`. Time, distance, pace, splits and gaps stay. Repeating it is harmless.

### Drawing the route (`crates/domain/src/fitness/route.rs`)

`pub fn draw(points: &[RoutePoint], whole: bool) -> RunRouteDrawing`, a pure function with its own types, which `running.rs` maps to the contract. `RoutePoint` has segment, latitude and longitude.

1. Turn points into metres: `y = -R * (lat - lat0)`, `x = R * cos(lat0) * (lon - lon0)`, in radians, with the first point as reference, and the difference of longitudes brought into -180 to 180.
2. Unless `whole`, remove every point less than 200 m (`HIDDEN_ENDS_M`, haversine) from the first or the last point of the run, wherever it is in the run. A removed point splits its line, so passing the home again in the middle is hidden too.
3. Drop lines with fewer than 2 points. If none is left: `EndsOnly` when the whole route would have a line, otherwise `TooShort`.
4. Fit the rest into the square: `scale = 960 / max(width, height, 100 m)`, centred. The 100 m keep noise on the spot from filling the drawing. The frame comes from the visible points only.
5. Leave out points closer than 2 units to the last kept one, but keep the first and last of each line. While more than 3,000 points are left, double the 2 units, at most 10 times.
6. `start` and `end` are set only when `whole`.

`Deleted` comes from `route_deleted_at_ms`, without calling this function.

### Checks before a start (`crates/domain/src/fitness/readiness.rs`)

`PhoneFacts` is what Kotlin reports (below). `check(&PhoneFacts) -> Readiness`:

- `problem`: `NoGps` without a receiver, otherwise `LocationOff` when the GPS provider is off.
- `asks_permission`: precise location is not allowed yet.
- `ScreenOffStopsGps`: location power-save mode 1, 2 or 4 (GPS off, all off, or requests throttled with the screen off).
- `BackgroundRestricted`, `NotificationsOff`: as reported. All warnings that apply are listed in this order.
- `maker`: from the manufacturer's name in lower case. `samsung`; `xiaomi`, `redmi`, `poco`; `oppo`, `realme`, `oneplus`; `vivo`; `huawei`, `honor`; anything else is `Other`.

`run_start` and `run_resume`, also for an interrupted run, go through one function in `run_commands.rs`: receiver, permission question, location switched on, then the question about notifications, whose refusal is accepted. For a new run, `activity`/`open` is reported before any question is asked. Only then does the run change and the service start.

## Kotlin

| Plugin command | Request | Response |
|---|---|---|
| `recordingCheck`, new | none | `{ hasGps, precise, approximate, locationOn, notificationsOn, locationPowerSaveMode, backgroundRestricted, manufacturer }` |
| `phonePageOpen`, from Phase 2 | `page` can also be `LOCATION` | none |
| `locationPermission` | none | Adds `APPROXIMATE`, when coarse but not fine was granted. `PermissionResult` in the plugin gets `Approximate` |
| `recordingStart`, `recordingRefresh` | unchanged | unchanged |

- `locationOn` is `LocationManager.isProviderEnabled(GPS_PROVIDER)`, only asked when `hasGps`. `notificationsOn` is `areNotificationsEnabled()`. `locationPowerSaveMode` is `PowerManager.getLocationPowerSaveMode()`, and `backgroundRestricted` is `ActivityManager.isBackgroundRestricted()`. Both exist since API 28.
- `phonePageOpen` with `LOCATION` uses `ACTION_LOCATION_SOURCE_SETTINGS`. If no screen answers, for any page, it opens `ACTION_SETTINGS`.
- The Rust side is `recording_check<T: DeserializeOwned>()`.

**`RecordingService`**

- K1. Actions: `start`, `refresh`, `pause`, `resume`, and new `finish`, which sends `FINISH`. `bridge.rs` accepts `FINISH` besides `PAUSE` and `RESUME`.
- K2. An action other than `start` without a session ends the service with `stopSelf(startId)`. Today such a service stays alive without work.
- K3. If `startForeground` throws, the service ends itself. The core notices the silence (G5, G19).
- K4. Wake lock `fitnesscircle:recording`, partial, not reference counted: acquired for 60 s when the state is `RECORDING`, renewed by each heartbeat, released on pause, finish and `onDestroy`. Manifest: `WAKE_LOCK`.
- K5. The heartbeat stays at 10 s, GPS stays at 1 s and stops while paused.
- K6. After 3 failed calls to the core in a row, other than `NOT_FOUND`, the notification says that the run is not being saved. The next success removes this.
- K7. Notification: renewed at once when state, signal or the text of K6 changes, otherwise at most every 10 s.

| State | Title | Text | Actions |
|---|---|---|---|
| Recording | Recording your run | `2.34 km · 5:10 /km` (current pace, or only the distance). Chronometer with `when = now - activeMs` | Pause |
| Recording, no signal | Recording your run | Waiting for GPS, or `2.34 km · Waiting for GPS` | Pause |
| Not being saved | Recording your run | Your run is not being saved. Free some storage. | Pause |
| Paused | Run paused | `12:34 · 2.34 km`, no chronometer | Resume, Finish |

- K8. The version for a locked screen has only the title: no chronometer, no time of day, no number, no action.
- K9. `showInterrupted` becomes `RecordingService.showInterrupted(context)`. It posts its notification only if the core reports a run with state `INTERRUPTED`. It is called when Android recreates the service without an intent, and by `RescheduleReceiver` after `BOOT_COMPLETED` and `MY_PACKAGE_REPLACED`. The order there is: reminders first, then this.
- K10. Kotlin logs error codes only, never a position or a total.

## App shell

- S1. `Resumed` and the beginning of `run_watch` call `keep_alive`: when `needs_service()` is true, start the service again, which is allowed because the app is visible. If this fails, pause the run as `keep_recording` does now. While `run_watch` is active and the window is not suspended, this check is repeated every 15 s, so that a service that ends or fails while the app is open is noticed too. If two restarts in a row bring no newly saved moment within 15 s each, the run is paused the same way, instead of trying for ever.
- S2. `run_watch` sends nothing between `WindowEvent::Suspended` and `Resumed`, then sends the newest state. This saves work while the screen is off. Tauri 2.13.1 has both events. If the emulator shows that Android does not deliver `Suspended`, leave S2 out and note it here.

## Joins with Phases 2 and 3

| Join | Rule |
|---|---|
| Totals and goals | A finished run is an ordinary `activity_sessions` row: type `RUNNING`, source `GPS`, day of its start. It counts as one workout, with `active_ms` for minutes and `distance_m` for the weekly running distance. A missing distance is left out of the sum and shown as not available, never as 0. No second statistic is made here |
| Pace | `activity_get` and the record "fastest run" of `progress.rs` subtract `no_signal_ms` (G9), so that one run never has two paces |
| Statistics rule | `status = 'COMPLETED' AND superseded_by IS NULL` stays the only condition. An open run counts nowhere |
| Overlap | `overlap::resolve(connection, id)` of Phase 3. The run wins against an import that came before or comes later, and is never merged with a manual or gym entry (H12). Phase 3 already adds the call for a finished run. Phase 4 keeps it and tests it (G17) |
| Choice of the person | `activity-view` already mounts Phase 3's `ActivityOrigin.svelte`. `counted` in `RunSummary` follows `superseded_by` |
| One finished run | The screen `activity-view` of Phase 2 shows totals, title, notes and "Delete". For source `GPS` it also mounts `RunDetail.svelte`. No second detail screen is made |
| Title and notes | `activity_update` with the scope `WORDS`. Times, distance and type of a run cannot be changed |
| Plan | "Start" on a planned `RUNNING` workout opens `run` with the occurrence instead of the timer, and `run_start` passes it on. The plan then says "In progress" and "Done" by Phase 2's status rule. After `run_start`, `run_finish` and `run_discard` the shell rebuilds the reminders like after `timer_start`. Finishing from the notification needs no rebuild, because neither state has a reminder |
| Deleting a run | `activity_delete`. The foreign keys remove route and splits, and a superseded import counts again. It must answer `NOT_FOUND` for an unfinished run, and call `empty_journal` for source `GPS` |
| Activity tab | Its first part already shows the open run with "Continue". The link "Run with GPS (trial)" becomes the button "Start run" beside "Gym workout" and "Timer", and the link "Run history" is added |
| Adding a run by hand | Route `activity-edit` with `id: null`, and the occurrence if there is one |

## Screens

New folder `apps/mobile/src/features/run/`. The route `run` exists since Phase 2; its screen moves here and replaces the trial. It gets an optional `occurrence`. New routes in `router.svelte.ts`: `runs` and `run-battery`. `run` and `run-battery` are also allowed while signed out (T12).

| File | Content |
|---|---|
| `lib/run.svelte.ts` | One store for the open run. The shell calls `watch()` when it opens, for every session state. No screen calls `watchRun` itself. Time runs on in the display between two updates while `RECORDING`, for at most 15 s after the last one |
| `RunBar.svelte` | Above the tab bar, and on the welcome screen, whenever a run is open, except on `run` and on the Activity tab, which shows it already. State, time and distance; for `INTERRUPTED` "Your run was interrupted". A tap opens `run` |
| `RunScreen.svelte` | See the states below |
| `Runs.svelte` | List by `Pager`: date, distance, time, average pace, and `origin.notCounted` when `counted` is false. Empty: "No runs yet" |
| `RunDetail.svelte` | Part of `activity-view`: gaps, splits, route, "Delete route" |
| `RouteShape.svelte` | An SVG with `viewBox="0 0 1000 1000"`, one `polyline` for each line, `role="img"` with a name |
| `BatteryHelp.svelte` | Text for the maker of this phone, the texts of the others behind "Another phone", and "Open app settings" |

**`run` screen**

| State | Shows |
|---|---|
| Checking | `Loading` |
| No run, problem `NO_GPS` | Text, and "Add a run by hand" (`activity-edit`). No start button |
| No run, `LOCATION_OFF` | Text, "Open location settings", "Check again" |
| No run, ready | If `asksPermission`, why the precise location is needed, before Android asks. Warnings, each with "Open app settings" (`SCREEN_OFF_STOPS_GPS`: text only). "Start run". A link to the battery help |
| Start refused | The error text. For `location`/`blocked` and `approximate` also "Open app settings" |
| Recording | Time, distance, current pace, average pace, last kilometre. "Pause", "Finish" |
| Recording without a signal | The same, and "Waiting for GPS. Time goes on, distance does not." It asks `run_check` once at this moment, and shows "Location is switched off" with its button when that is the reason |
| Paused | The same values without current pace. "Resume", "Finish" |
| Interrupted | What was saved, why this can happen, "Continue run", "Save what was recorded", "Discard run", and the battery help |

"Finish" asks "Finish this run?" with "Save run", "Discard run" and "Cancel". Discarding asks once more. After saving, `activity-view` opens in place of this screen, also when the run was finished from the notification while the screen was open. A `COMPLETED` state that arrives first after opening the app is ignored. The page checks again whenever it becomes visible, because the person may come from Android's settings. State changes are announced with `role="status"`, running numbers are not.

**`RunDetail` in `activity-view`**: "GPS was missing for 2:10. This time counts, but no distance was added." when `noSignalMs > 0`; "Nothing was recorded for 5:00. This time does not count." when `gapMs > 0`; splits as a table with kilometre, time, pace and a mark with text for `hasGap`; the route. Without splits (no distance, or a run of the trial) the section "Kilometres" is left out.

| Route | Shows |
|---|---|
| `AVAILABLE`, `whole: false` | Drawing, "Everything within 200 m of the start and end is hidden.", "Show whole route", "Hide route" |
| `AVAILABLE`, `whole: true` | Drawing with both ends marked, "This shows where you started and ended. Hide it before you take a screenshot.", "Hide start and end", "Hide route" |
| Hidden by the person | "Show route", which returns to the first row |
| `ENDS_ONLY` | "This run stayed close to its start and end.", "Show whole route" |
| `TOO_SHORT` | "There are too few GPS points to draw a route." |
| `DELETED` | "You deleted the route of this run." |

Below: "This drawing has no map. The route never leaves this phone.", "Delete route" (asks: distance, time and splits stay, the route cannot be recovered).

**Numbers**: time `m:ss`, from one hour `h:mm:ss`; distance with two decimals and the locale's separator; pace `m:ss /km`; missing values "Not available", on the live screen "–" with that text for TalkBack.

### Texts

New part `lib/i18n/run.ts`. The `run.*` keys of `activity.ts` move there. `run.start`, `run.pause`, `run.resume`, `run.finish`, `run.distance`, `run.interrupted`, `run.continue`, `run.save`, `run.discard`, `run.discard.title`, `run.discard.text` and `run.unavailable` keep their texts. `run.points` and the word "Test" go away.

| Key | English | Vietnamese |
|---|---|---|
| `run.title` | Run | Chạy bộ |
| `run.history` | Run history | Lịch sử chạy |
| `run.none` | No runs yet | Chưa có buổi chạy nào |
| `run.time` | Time | Thời gian |
| `run.pace.now` | Current pace | Tốc độ hiện tại |
| `run.pace.average` | Average pace | Tốc độ trung bình |
| `run.split.last` | Last kilometre | Km vừa xong |
| `run.recording` | Recording | Đang ghi |
| `run.paused` | Paused | Đã tạm dừng |
| `run.bar.interrupted` | Your run was interrupted | Buổi chạy bị gián đoạn |
| `run.noSignal` | Waiting for GPS. Time goes on, distance does not. | Đang chờ GPS. Thời gian vẫn chạy, quãng đường thì chưa. |
| `run.why` | To measure your run, the app needs the precise location while a run is recorded. The route stays on this phone. | Để đo buổi chạy, ứng dụng cần vị trí chính xác trong lúc ghi. Đường chạy chỉ nằm trên điện thoại này. |
| `run.noGps` | This phone has no GPS, so it cannot record a run. | Điện thoại này không có GPS nên không ghi được buổi chạy. |
| `run.byHand` | Add a run by hand | Tự nhập buổi chạy |
| `run.locationOff` | Location is switched off on this phone. | Điện thoại đang tắt vị trí. |
| `run.openLocation` | Open location settings | Mở cài đặt vị trí |
| `run.openApp` | Open app settings | Mở cài đặt ứng dụng |
| `run.checkAgain` | Check again | Kiểm tra lại |
| `run.warn.SCREEN_OFF_STOPS_GPS` | Battery saver is on. It can stop GPS when the screen turns off. Turn it off for this run. | Đang bật tiết kiệm pin. GPS có thể dừng khi tắt màn hình. Hãy tắt tiết kiệm pin khi chạy. |
| `run.warn.BACKGROUND_RESTRICTED` | This phone limits the app in the background. Recording can stop when the screen turns off. | Điện thoại đang hạn chế ứng dụng chạy nền. Việc ghi có thể dừng khi tắt màn hình. |
| `run.warn.NOTIFICATIONS_OFF` | Notifications are off. You will not see the run outside the app. | Thông báo đang tắt. Bạn sẽ không thấy buổi chạy khi ở ngoài ứng dụng. |
| `run.finish.title` | Finish this run? | Kết thúc buổi chạy? |
| `run.finish.save` | Save run | Lưu buổi chạy |
| `run.interrupted.why` | The phone stopped the app or was switched off. Everything up to then is saved. | Điện thoại đã dừng ứng dụng hoặc bị tắt. Phần trước đó đã được lưu. |
| `run.gap.signal` | GPS was missing for {time}. This time counts, but no distance was added. | Mất GPS trong {time}. Thời gian này vẫn tính, nhưng không cộng quãng đường. |
| `run.gap.lost` | Nothing was recorded for {time}. This time does not count. | Không ghi được trong {time}. Thời gian này không tính. |
| `run.splits` | Kilometres | Từng km |
| `run.split.gap` | GPS or recording was missing for a while | Có lúc mất GPS hoặc không ghi được |
| `run.route` | Route | Đường chạy |
| `run.route.name` | Shape of your route, without a map | Hình đường chạy, không có bản đồ |
| `run.route.private` | This drawing has no map. The route never leaves this phone. | Hình này không có bản đồ. Đường chạy không rời khỏi điện thoại này. |
| `run.route.trimmed` | Everything within 200 m of the start and end is hidden. | Đã ẩn phần trong vòng 200 m quanh điểm đầu và điểm cuối. |
| `run.route.whole` | This shows where you started and ended. Hide it before you take a screenshot. | Hình này cho thấy điểm đầu và điểm cuối. Hãy ẩn đi trước khi chụp màn hình. |
| `run.route.showWhole` | Show whole route | Hiện cả đường chạy |
| `run.route.hideEnds` | Hide start and end | Ẩn điểm đầu và điểm cuối |
| `run.route.hide` | Hide route | Ẩn đường chạy |
| `run.route.show` | Show route | Hiện đường chạy |
| `run.route.ENDS_ONLY` | This run stayed close to its start and end. | Buổi chạy này chỉ ở gần điểm đầu và điểm cuối. |
| `run.route.TOO_SHORT` | There are too few GPS points to draw a route. | Có quá ít điểm GPS để vẽ đường chạy. |
| `run.route.DELETED` | You deleted the route of this run. | Bạn đã xóa đường chạy của buổi này. |
| `run.route.delete` | Delete route | Xóa đường chạy |
| `run.route.delete.text` | Distance, time and kilometres stay. The route cannot be recovered. | Quãng đường, thời gian và từng km vẫn còn. Đường chạy không lấy lại được. |
| `run.battery` | If recording stops when the screen is off | Nếu việc ghi dừng khi tắt màn hình |
| `run.battery.other` | Another phone | Điện thoại khác |
| `run.battery.note` | Names can differ on your phone. | Tên mục trên máy bạn có thể khác. |
| `field.location.denied` | The app may not use the location, so it cannot record a run. You can still add a run by hand. | Ứng dụng chưa được dùng vị trí nên không ghi được. Bạn vẫn có thể tự nhập buổi chạy. |
| `field.location.blocked` | Allow the location in the app settings: Permissions, Location, "While using the app", with precise location. | Hãy cho phép trong cài đặt ứng dụng: Quyền, Vị trí, "Khi dùng ứng dụng", và bật vị trí chính xác. |
| `field.location.approximate` | A run needs the precise location. The approximate one can be wrong by kilometres. | Cần vị trí chính xác để ghi. Vị trí gần đúng có thể lệch vài km. |
| `field.location.off` | Location is switched off on this phone. Switch it on, then start again. | Điện thoại đang tắt vị trí. Hãy bật lên rồi bắt đầu lại. |
| `field.gps.missing` | as `run.noGps` | như `run.noGps` |
| `field.run.tooLong` | This run has reached 24 hours. Save or discard it. | Buổi chạy đã đủ 24 giờ. Hãy lưu hoặc bỏ. |

Battery help, `run.battery.<MAKER>`. **These paths come from general knowledge and were not checked on any phone.** The owner checks the one for the OPPO in the [field protocol](013-running-tracker/field-protocol.md).

| Maker | English | Vietnamese |
|---|---|---|
| `SAMSUNG` | App settings, Battery: choose "Unrestricted". In Battery, Background usage limits: remove the app from "Sleeping apps". | Cài đặt ứng dụng, Pin: chọn "Không hạn chế". Trong Pin, Giới hạn sử dụng nền: bỏ ứng dụng khỏi "Ứng dụng ngủ". |
| `XIAOMI` | App settings, Battery saver: choose "No restrictions". Also turn on "Autostart". | Cài đặt ứng dụng, Tiết kiệm pin: chọn "Không hạn chế". Bật thêm "Tự khởi chạy". |
| `OPPO` | App settings, Battery usage: allow background activity. | Cài đặt ứng dụng, Sử dụng pin: cho phép hoạt động nền. |
| `VIVO` | Settings, Battery, Background power consumption: allow this app. | Cài đặt, Pin, Tiêu thụ điện nền: cho phép ứng dụng này. |
| `HUAWEI` | Settings, Battery, App launch: choose "Manage manually" for this app and allow all three choices. | Cài đặt, Pin, Khởi chạy ứng dụng: chọn "Quản lý thủ công" cho ứng dụng này và bật cả ba mục. |
| `OTHER` | App settings, Battery: choose "Unrestricted". | Cài đặt ứng dụng, Pin: chọn "Không hạn chế". |

Android strings (`values`, `values-vi`), beside those that exist: `recording_finish` "Finish" / "Kết thúc"; `recording_not_saving` "Your run is not being saved. Free some storage." / "Buổi chạy chưa lưu được. Hãy giải phóng bộ nhớ."; `recording_distance` "%1$s km"; `recording_distance_pace` "%1$s km · %2$s /km".

## Privacy

- Positions exist only in `route_points` and, while a run is open, in its saved state. The API and the shared REST types have no field for them, and a test confirms that `bindings.ts` holds no `latitude` or `longitude`.
- Logs, errors and notifications hold no position. `redaction.rs` gets a recorded run with invented coordinates.
- Screenshots are not blocked, because people may want them. The first view hides both ends (T4).
- **Known limit**: the edge of the hidden area is a circle of 200 m around the start. Someone who recognises the streets from the shape could guess its centre. "Hide route" and "Delete route" are the safe choices, and the app draws no map.

## Files and owners

Work starts after the code of Phases 2 and 3 is merged. If they name a file or function differently, keep their name and this design's behavior.

| Owner | Files |
|---|---|
| Fixed before work starts, one commit | `crates/contracts/src/{lib,running,fitness,typescript}.rs`, `apps/mobile/src/lib/ipc/bindings.ts`, `crates/mobile-core/migrations/0006_running.sql` |
| Core | `crates/domain/src/fitness/{mod,recorder,route,readiness}.rs`, `crates/domain/tests/{recorder,route,readiness}.rs`, `crates/mobile-core/src/{runs,running,plans,activities,progress,lib}.rs`, `crates/mobile-core/tests/{runs,running,redaction}.rs` |
| Kotlin and shell | `plugins/android-platform/**`, `apps/mobile/src-tauri/{build.rs,capabilities/main.json,permissions/**}`, `apps/mobile/src-tauri/src/{run_commands,fitness_commands,bridge,watch,lib}.rs` |
| Screens | `apps/mobile/src/features/run/**`, `apps/mobile/src/lib/{run.svelte.ts,router.svelte.ts}`, `lib/i18n/{run,activity,state.svelte}.ts`, `Shell.svelte`, `features/activity/**`, `test/app.ts` |
| Integration, at the end | `docs/**`, `specs/013-running-tracker/{tasks,validation}.md` |

What the shell worker calls in the core, so that both can build at once:

```rust
// crates/domain
pub fn readiness::check(facts: &PhoneFacts) -> Readiness;   // PhoneFacts: Deserialize, camelCase
// RunService, besides what exists
pub async fn needs_service(&self) -> bool;
pub async fn start(&self, utc_offset_minutes: i32, occurrence: Option<OccurrenceRef>) -> Result<ActiveRun, CoreError>;
// crates/mobile-core/src/running.rs
pub async fn list(storage: &Storage, cursor: Option<&str>) -> Result<Page<RunSummary>, CoreError>;
pub async fn get(storage: &Storage, id: Uuid) -> Result<RunDetail, CoreError>;
pub async fn route(storage: &Storage, id: Uuid, whole: bool) -> Result<RunRoute, CoreError>;
pub async fn delete_route(storage: &Storage, id: Uuid, now_ms: i64) -> Result<RunDetail, CoreError>;
```

`Readiness` has the fields of `RunCheck` with domain enums of the same names. `run_commands.rs` maps them.

## Only the owner can do

- The outdoor, screen-off and battery measurements of the [field protocol](013-running-tracker/field-protocol.md). Until then F12 is built, not accepted, and no phone is listed as verified.
- A second phone, from Samsung or Xiaomi (D4). The OPPO alone does not show how other makers behave.
- Checking the battery texts against real menus.
- Google Play's declarations for the foreground service and precise location, with a video of a run being started (Phase 5).
