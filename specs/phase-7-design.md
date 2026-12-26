# Phase 7: expansion, shared design

The owner asked on 2026-12-25 to build all remaining phases without waiting. That is taken as approval to build what this file marks "Build now". It is not taken as approval for anything that needs a change of the constitution, money, an account or an outside service. The owner has not reviewed this text and can change any decision later.

F21 is a list of eleven ideas. Two are built: a **year recap** and **training details**. Both are read-only views of records that are already on the phone. The specification is in [020-recap-and-training](020-recap-and-training/spec.md). Where they differ, this file wins.

There is no migration, API route, Kotlin, permission, dependency, account or cost in this phase. Phone migration 0009 is not needed: everything is calculated when a screen opens. The installed app and the server are not affected.

## Decision for each idea

| Idea | Decision | Reason |
|---|---|---|
| Annual recap | **Build now**, on the phone, without sharing | Uses existing records, needs no connection, and gives a reason to keep them |
| Advanced training analytics | **Build now**, a small part: sets by muscle group, weight lifted by week, running pace by week, best 1, 5 and 10 km | These are sums of what the person recorded. Everything that would judge the body is left out, see [Left out](#left-out-of-training-details) |
| Advanced widgets | **Later.** The owner decides which figure a second widget shows, after using the first one | F17 in Phase 6 makes the first widget. Nobody has used it yet, so a second one would be a guess |
| Wear OS app | **Later.** The owner would have to change Principle II of the constitution and provide a watch | The constitution allows phones only without a separate decision. Workouts from a watch already arrive through Health Connect (F11). Without a watch nothing could be tested |
| Direct Garmin API | **Not at all** | Garmin gives access only after approving an applicant, and delivers the data online ([program](https://developer.garmin.com/gc-developer-program/overview), looked at through search results on 2026-12-25). Health data would leave the phone, against Principle IV. Garmin workouts can come through Health Connect if Garmin's app shares them |
| AI fitness assistant | **Not at all**. Replaced on 2026-12-26: the owner asked for it, see [Phase 8](phase-8-design.md) | An online model costs money and would receive health data, which the privacy model forbids. A model on the phone would be large and could give advice that sounds medical |
| Virtual pets | **Not at all**, until the owner asked for one on 2026-12-26: [F26](025-companion/spec.md), where rest costs nothing | A pet that suffers when nobody trains punishes rest days, which the constitution forbids. One that does not react has no use here |
| Premium themes | **Not at all** | Light and dark themes exist and are free. The only purpose would be to sell something |
| Subscriptions | **Not at all** | Nothing in the app is for sale. Payments need a merchant account, support and tax work, and an outside service |
| Public event discovery | **Not at all** | The product requirements rule out public discovery. It would show strangers where and when people meet, and needs moderation. Events inside a group are F20 |
| Real-time group sessions | **Not at all** | It would send activity or location to others while a person trains, without a preview of each value. It also needs a permanent connection, while training must work offline. Friends can agree on a time with F20 |

"Not at all" means that no work is planned and no preparation is left in the code. Only a new decision by the owner reopens it.

## Decisions for what is built

| # | Decision | Reason |
|---|---|---|
| X1 | One command for each screen. Nothing is stored | A stored result would be wrong after a record is changed, imported or deleted |
| X2 | The recap covers a calendar year by local date. The present year can be opened at any time and says "so far" | No special season, no notification, no waiting for December |
| X3 | No sharing from the recap, and no button for a picture | A shared summary describes one activity and has a preview for each field. A year would need new fields on the server. A screenshot stays the person's own choice |
| X4 | No comparison with the year before, with other people or with an average | A smaller number would read as a failure. Both years can be opened |
| X5 | Steps and heart rate are not shown in either screen | Steps exist only from the day Health Connect was connected, so a yearly sum would be wrong. Heart rate would invite medical reading |
| X6 | Best times are made of whole kilometres, counted from the start of a run | They come from the splits of Phase 4, so they survive the deletion of a route. A slightly faster stretch between two marks is missed. The screen says so |
| X7 | Running pace is a table, not a bar chart | With pace, a longer bar would mean slower |
| X8 | No arrow, percent, colour or word that calls a change good or bad | The person knows whether less was the plan |

### Left out of training details

Fitness level, VO2max, training load, readiness, recovery, fatigue, injury risk, heart rate zones, calories and predicted race times: each would be a claim about the body that this app cannot support. An estimated one-repetition maximum is left out too, because it could tempt somebody to try a weight that nobody tested.

## Types

New file `crates/contracts/src/training.rs`, with `pub mod training; pub use training::*;` in `lib.rs`. `typescript.rs` declares every type and lists both commands. Then run `pnpm types`. `TypeTotals`, `ActivityRecord`, `Exercise` and `MuscleGroup` come from `fitness.rs` of Phase 2.

```rust
//! Year recap and training details (Phase 7). These values never leave the phone.
//! Dates are `YYYY-MM-DD`, local. Weeks begin on Monday. `null` means not available, which differs from zero.

use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use crate::{ActivityRecord, Exercise, MuscleGroup, TypeTotals};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RecapRequest {
    /// `null` for the newest year with a workout.
    pub year: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Recap {
    /// Years with at least one workout, newest first.
    pub years: Vec<i32>,
    /// `null` only when `years` is empty.
    pub recap: Option<YearRecap>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct YearRecap {
    pub year: i32,
    /// The year has not ended.
    pub so_far: bool,
    pub workouts: u32,
    pub active_ms: i64,
    /// Days with at least one workout.
    pub active_days: u32,
    pub best_weeks_in_a_row: u32,
    pub months: Vec<RecapMonth>,
    /// `null` when only one month has workouts.
    pub busiest_month: Option<u32>,
    /// Longest time first.
    pub types: Vec<TypeTotals>,
    pub without_distance: u32,
    pub records: Vec<ActivityRecord>,
    /// `null` without a set.
    pub gym: Option<RecapGym>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RecapMonth {
    /// 1 is January.
    pub month: u32,
    pub workouts: u32,
    pub active_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RecapGym {
    pub sets: u32,
    pub sets_without_weight: u32,
    /// Weight times repetitions. `null` when no set has a weight.
    pub lifted_g: Option<i64>,
    /// At most 3, most sets first.
    pub exercises: Vec<ExerciseSets>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ExerciseSets {
    pub exercise: Exercise,
    pub sets: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Training {
    /// Every muscle group in the order of `MuscleGroup`, this week and the 3 before. Empty without a set.
    pub muscles: Vec<MuscleSets>,
    /// 12 weeks, oldest first. Empty without a set in them.
    pub gym_weeks: Vec<GymWeek>,
    /// Only weeks with a run that counts, of the last 12, newest first.
    pub run_weeks: Vec<RunWeek>,
    /// By distance, shortest first. A distance that was never run is missing.
    pub best_runs: Vec<BestRun>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct MuscleSets {
    pub muscle_group: MuscleGroup,
    pub sets: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct GymWeek {
    pub week_start: String,
    pub sets: u32,
    pub sets_without_weight: u32,
    /// 0 without a set. `null` when no set of the week has a weight.
    pub lifted_g: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RunWeek {
    pub week_start: String,
    pub runs: u32,
    pub distance_m: f64,
    pub pace_s_per_km: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct BestRun {
    /// 1, 5 or 10.
    pub kilometres: u32,
    pub active_ms: i64,
    pub session_id: Uuid,
    pub date: String,
}
```

| Command | Request | Response |
|---|---|---|
| `recap_get` | `RecapRequest` | `Recap` |
| `training_get` | none | `Training` |

Both need a signed-in person (`core.signed_in()`), which works offline. A year without a counted workout is `NOT_FOUND`. There is no other new error. In `mobile-core`, both follow the shape of Phase 2:

```rust
// crates/mobile-core/src/training.rs
pub async fn recap_get(storage: &Storage, now: &Now, request: RecapRequest) -> Result<Recap, CoreError>;
pub async fn training_get(storage: &Storage, now: &Now) -> Result<Training, CoreError>;
```

## Reading

`mobile-core` only loads rows. Sums, order and ties are pure functions in `crates/domain/src/training.rs`. Queries 1 to 3 of one call run in one read transaction, so that a running import cannot mix two states; `training_get` uses 2 to 4.

```sql
-- 1. Years.
SELECT DISTINCT CAST(substr(local_date, 1, 4) AS INTEGER) FROM activity_sessions
WHERE status = 'COMPLETED' AND superseded_by IS NULL ORDER BY 1 DESC;

-- 2. Workouts between two dates.
SELECT a.id, a.activity_type, a.local_date, a.started_at_ms, a.active_ms, a.distance_m,
       COALESCE(r.no_signal_ms, 0)
FROM activity_sessions a LEFT JOIN running_sessions r ON r.session_id = a.id
WHERE a.status = 'COMPLETED' AND a.superseded_by IS NULL AND a.local_date BETWEEN ?1 AND ?2
ORDER BY a.started_at_ms, a.id;

-- 3. Sets between two dates: count, count without a weight, grams or NULL.
SELECT a.local_date, e.id, e.name, e.muscle_group, e.is_custom,
       COUNT(*), SUM(s.weight_g IS NULL), SUM(s.reps * s.weight_g)
FROM activity_sessions a
JOIN workout_exercises w ON w.session_id = a.id
JOIN exercises e ON e.id = w.exercise_id
JOIN workout_sets s ON s.workout_exercise_id = w.id
WHERE a.status = 'COMPLETED' AND a.superseded_by IS NULL AND a.local_date BETWEEN ?1 AND ?2
GROUP BY a.local_date, e.id;

-- 4. Kilometres of all counted runs.
SELECT a.id, a.local_date, p.position, p.distance_m, p.active_ms, p.has_gap
FROM activity_sessions a JOIN run_splits p ON p.session_id = a.id
WHERE a.status = 'COMPLETED' AND a.superseded_by IS NULL
ORDER BY a.started_at_ms, a.id, p.position;
```

These four were run in SQLite 3.54 on migrations 0001 to 0003 and the proposed 0004 to 0006, with a run, its imported copy and a gym workout. The Rust types were compiled in a copy of `crates/contracts` together with those of Phase 2. The rules have not been run.

## Rules

"Today" is the local date of `Now` in its zone. "Counted" is the condition in the queries: completed, and not replaced by another record. An archived exercise still counts.

### Year recap

- Y1. A workout belongs to the year of its `local_date`. `so_far` is true when the year is not before the year of today.
- Y2. `months` begins in January, or in the month of the very first counted workout when that is in this year. It ends in December, or for the present year in the later of today's month and the last month with a workout. Months in between without a workout are 0. So months before the person used the app, or still to come, are absent and not 0. The very first workout is in this year when it is the oldest of query 1; then it is the first row of query 2.
- Y3. `busiest_month`: most workouts, then most time, then the earliest.
- Y4. `types` and `without_distance` follow Phase 2: longest time first, then the order of `ActivityType`; RUNNING, WALKING, CYCLING and SWIMMING without a distance are counted. There is no distance over all types, because 1 km of swimming and 1 km of cycling do not add up to something useful.
- Y5. `best_weeks_in_a_row` uses only workouts of this year. A row over New Year is cut there.
- Y6. `records` uses the function of Phase 2 for longest run, fastest run and longest workout, with its limits, ties and Phase 4's pace, on the workouts of this year.
- Y7. `gym`: all sets of the year. `exercises` by most sets, then by ID.

Y5 and Y6 call the functions in `progress.rs`. If Phase 2 built them as SQL over all time, move them to a function on plain rows that both use. The rule must exist once.

### Training details

- A1. A week is Monday to Sunday. The last week is the present one.
- A2. `muscles` covers 4 weeks and lists all seven groups, also with 0. An exercise belongs to its one group. No target or balance is named.
- A3. `lifted_g` is the sum of weight times repetitions as entered. Sets without a weight are counted apart and add nothing. A week without any set has 0. A week whose sets all have no weight has `null`.
- A4. A run counts for `run_weeks` when its type is RUNNING, its distance is at least 1 km, and its average speed over `active_ms - no_signal_ms` is above 0 and at most 12.5 m/s. This is the condition of "fastest run". Every source counts.
- A5. The pace of a week is `average_pace_s_per_km(sum of active_ms - no_signal_ms, sum of distance)`. It is not the average of the paces.
- A6. `best_runs`, for N of 1, 5 and 10: the smallest sum of `active_ms` over N splits of one run, with positions that follow each other, each at least 999.99 m long and without `has_gap`. Ties: the earliest run. Time without recording and pauses are not part of `active_ms`. Runs without splits, such as imported or manual ones, take no part.

## Screens

New folder `apps/mobile/src/features/training/`. New routes in `router.svelte.ts`: `recap` and `training`, both without parameters. `Progress.svelte` gets two links at its end, "Your year" and "Training details", also when it is empty.

Both screens have loading, error with "Try again", empty and content, and ask again when the app comes back to the front. They use `BarChart.svelte` of Phase 2, which brings the table and the text for TalkBack.

**`Recap.svelte`**

| State | Shows |
|---|---|
| Empty | "Your year appears here after the first activity." |
| Content | A native select "Year" when there is more than one. Then the sections below |
| The chosen year is gone (`NOT_FOUND`) | Asks again with `year: null` |

1. Heading "2026", with "2026 so far" when `soFar`. Workouts, time, days with a workout, most weeks in a row.
2. Chart "Workouts by month", and "Most workouts: March" when `busiestMonth` is set.
3. By type: workouts, time, distance or "Not available". Below it the note about missing distances, only when `withoutDistance > 0`.
4. Records, each opens `activity-view`. Left out when empty.
5. Gym: sets, weight lifted or "Not available", the exercises. Left out when `gym` is null.
6. "This recap is made on your phone and is not shared."

**`Training.svelte`**

| Section | Content | Without data |
|---|---|---|
| Sets by muscle group | List with name and number, the last 4 weeks | "No sets in the last 4 weeks" |
| Weight lifted | Chart in kilograms over 12 weeks, the note about how it is counted, and the note about sets without a weight | "No sets in the last 12 weeks" |
| Running pace | Table: week, runs, distance, pace | "No runs of 1 km or more in the last 12 weeks" |
| Best times | 1 km, 5 km, 10 km with time and date. Each opens `activity-view` | "Record a run with GPS to see your best times" |

At the end: "These are sums of your own records. They are not medical advice."

Numbers follow Phases 2 and 4. Lifted weight is shown in whole kilograms with the locale's separators; the page rounds only for display.

### Texts

New part `lib/i18n/training.ts`, joined in `state.svelte.ts`. Types, records, muscle groups, months, "Not available", "Time" and "Workouts" use the texts and formatters of Phase 2.

| Key | English | Vietnamese |
|---|---|---|
| `recap.title` | Your year | Một năm của bạn |
| `recap.year` | Year | Năm |
| `recap.soFar` | {year} so far | {year} đến nay |
| `recap.empty` | Your year appears here after the first activity. | Một năm của bạn sẽ hiện ở đây sau buổi tập đầu tiên. |
| `recap.days` | Days with a workout | Số ngày có tập |
| `recap.weeks` | Most weeks in a row with a workout | Số tuần liên tiếp có tập nhiều nhất |
| `recap.months` | Workouts by month | Số buổi tập theo tháng |
| `recap.busiest` | Most workouts: {month} | Tập nhiều nhất: {month} |
| `recap.types` | By type | Theo loại |
| `recap.records` | Records of this year | Kỷ lục trong năm |
| `recap.gym` | Gym | Tập gym |
| `recap.exercises` | Exercises with the most sets | Bài tập nhiều hiệp nhất |
| `recap.private` | This recap is made on your phone and is not shared. | Bản tổng kết này được tạo trên điện thoại của bạn và không được chia sẻ. |
| `training.title` | Training details | Chi tiết tập luyện |
| `training.muscles` | Sets by muscle group, last 4 weeks | Số hiệp theo nhóm cơ, 4 tuần gần nhất |
| `training.muscles.none` | No sets in the last 4 weeks | Không có hiệp nào trong 4 tuần gần nhất |
| `training.sets` | Sets | Số hiệp |
| `training.lifted` | Weight lifted (kg) | Tổng mức tạ (kg) |
| `training.lifted.note` | Weight times repetitions, as you entered them. | Mức tạ nhân số lần, theo số bạn đã nhập. |
| `training.lifted.without` | {count} sets have no weight and are not in this sum. | {count} hiệp không có mức tạ nên không được cộng vào đây. |
| `training.lifted.none` | No sets in the last 12 weeks | Không có hiệp nào trong 12 tuần gần nhất |
| `training.pace` | Running pace by week | Tốc độ chạy theo tuần |
| `training.pace.note` | Runs of at least 1 km. | Các buổi chạy từ 1 km trở lên. |
| `training.pace.none` | No runs of 1 km or more in the last 12 weeks | Không có buổi chạy nào từ 1 km trong 12 tuần gần nhất |
| `training.week` | Week of {date} | Tuần từ {date} |
| `training.runs` | Runs | Số buổi chạy |
| `training.best` | Best times | Thời gian tốt nhất |
| `training.best.note` | Whole kilometres of one GPS run. Pauses are not counted. | Tính theo từng km trọn vẹn trong một buổi chạy có GPS. Không tính lúc tạm dừng. |
| `training.best.none` | Record a run with GPS to see your best times | Hãy ghi một buổi chạy bằng GPS để xem thời gian tốt nhất |
| `training.notMedical` | These are sums of your own records. They are not medical advice. | Đây là số liệu cộng từ các buổi tập của bạn, không phải lời khuyên y tế. |

## Privacy

- Nothing of this phase reaches the server, a notification, a widget or a log. The API has no field for these values. Errors and logs hold neither values nor exercise names.
- Nothing new is stored, so the export and deletion of Phase 5 need no change.

## Files and owners

Work starts after the code of Phases 2 to 4 is merged. If they name a file or function differently, keep their name and this design's behavior.

| Owner | Files |
|---|---|
| Fixed before work starts, one commit | `crates/contracts/src/{lib,training,typescript}.rs`, generated `bindings.ts` |
| Core and shell | `crates/domain/src/{lib,training,progress}.rs`, `crates/domain/tests/training.rs`, `crates/mobile-core/src/{lib,training,progress}.rs`, `crates/mobile-core/tests/{training,redaction}.rs`, `apps/mobile/src-tauri/{build.rs,capabilities/main.json}`, `apps/mobile/src-tauri/src/{fitness_commands,lib}.rs` |
| Kotlin | Nothing |
| Screens | `apps/mobile/src/features/training/**`, `features/progress/Progress.svelte`, `lib/router.svelte.ts`, `Shell.svelte`, `lib/i18n/{training,state.svelte}.ts`, `test/app.ts` |
| Integration, at the end | `docs/**`, `specs/020-recap-and-training/{tasks,validation}.md` |

## Only the owner can do

- Decide on a Wear OS app: change Principle II and provide a watch, or leave it out.
- Decide on a second widget after using the first.
- Look at both screens with real records and say whether they are useful. If not, they can be removed without touching any data.
- Check the Vietnamese texts.

## Known limits

- Best times miss a faster stretch that begins between two kilometre marks.
- The weight of two dumbbells is what the person entered, one or both.
- A year holds only what is on this phone. Records lost with an earlier phone are missing.
