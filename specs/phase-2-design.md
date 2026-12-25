# Phase 2: shared design

The owner asked on 2026-12-25 to build all remaining phases without waiting. That instruction is taken as approval to build Phase 2 without a separate review. The owner has not reviewed these documents and can change any point later.

It covers F08 (007-activity-tracking), F09 (008-gym-tracker), F06 (009-workout-planner), F07 without remote notifications (010-reminders), and F13 and F14 (011-goals-analytics). Everything is stored in the local database and works in airplane mode. No API route, dependency, Android permission, account or cost is added.

This file wins over the five specifications where they differ. The SQL and the Rust types below were loaded into SQLite and compiled in a copy of `crates/contracts`; the rules have not been run.

## First question for the owner

**D9: should the app encrypt its own database?** ROADMAP recommends it, with the key in Android Keystore. This design decides against it, for the reason in the table: a lost key destroys the only copy of all records. From this phase on the database holds real records, so choosing encryption later costs more than now: each phone needs a one-time conversion (`sqlcipher_export` into a new file, a check, then a swap) that must survive an interruption, and from then on there is a key that can be lost. Nothing else in this design depends on the answer.

## Decisions

| # | Decision | Reason |
|---|---|---|
| D9 | **The local database is not encrypted by the app.** Android's storage encryption, the app's private folder and the ban on Android backup protect it. This differs from the roadmap's recommendation. The `sqlcipher` feature stays off | S4 shows a low cost: 99 ms instead of 2.4 ms to open. But the key would be in the Keystore, and [SECURITY_MODEL.md](../docs/SECURITY_MODEL.md#sign-in-and-sessions) already has to handle lost keys. A lost sign-in token means signing in again; a lost database key destroys the only copy of all records, because D8 has no backup. The extra protection covers only someone who can already read private files on an unlocked or rooted phone. SQLCipher also bundled an older SQLite with a known flaw. Decide again when an export or backup exists |
| D8 | Still no backup. Export comes in Phase 5 | Decided before |
| Q1 | A timer or gym workout is not a service. Its state is two clock readings in the database | It continues after the process ends or the phone restarts, without battery use. A GPS run still needs its service |
| Q2 | At most one run, timer or gym workout is open, as the index `one_open_activity` already demands | Two at once would count time twice |
| Q3 | A plan and a record are linked only when the person starts or adds the record from the plan | Guessing by day and type can be wrong |
| Q4 | "Done" on a plan without a record counts for the plan, not for statistics | No duration is invented |
| Q5 | A streak counts weeks with at least one workout. The current week never ends a streak | The constitution forbids required daily streaks and punishing rest days |
| Q6 | Weeks begin on Monday. Weights are in kilograms | One rule for plan, goals and charts. Other units can be added at the edge, because grams are stored |
| Q7 | A set has repetitions and an optional weight. Exercises measured in time, such as a plank, are not in the library | Smallest model that meets F09 |
| Q8 | Changing a repeating plan affects today and later. The past stays with the old plan | History must not change |
| Q9 | Rust gives Android at most the next 100 reminders | Each needs two alarms, and Android refuses more than 500 alarms per app |
| Q10 | A reminder shows the plan's title when the phone is unlocked. The locked screen shows only "Time for your workout" | "Skip" and "Done" are unsafe when nobody can see which workout they mean |
| Q11 | The end of a rest is signalled by an exact alarm with a listener, plus an inexact alarm | The first needs no permission, but Android can drop it when the app is in the background. The second then comes, usually within minutes, but Android allows itself up to an hour, and longer with battery saver. After 10 minutes nothing is signalled any more. The countdown in the notification is right in any case |
| Q12 | Quiet hours are off until the person sets them | They could delay a reminder past an early workout |
| Q13 | Signing out keeps an open timer or gym workout, and it continues at the next sign-in | The records stay on the phone anyway. A GPS run still blocks sign-out |
| Q14 | The test screens are removed. The GPS run stays as "Run with GPS (trial)", and Health Connect gets its own screen | Phases 3 and 4 finish them |
| Q15 | Two sessions recorded in FitnessCircle are never merged automatically | The person made both, and one would vanish from the totals without a word |
| Q16 | A record that was linked by mistake cannot be separated from its plan, only deleted | A link exists only because the person started or added the record from that plan. A second way to undo it is not worth a command |

## Migration

`crates/mobile-core/migrations/0004_personal_fitness.sql`. The other tables exist since migration 0001. `workout_schedules.cancelled_at_ms` is no longer written; rows that have it are ignored.

```sql
-- Tables of Phase 2 (specs/phase-2-design.md).

-- With schedule_id: the planned workout that this session fulfils, by its original date.
ALTER TABLE activity_sessions ADD COLUMN occurrence_date TEXT;
CREATE INDEX activity_by_schedule ON activity_sessions (schedule_id, occurrence_date)
  WHERE schedule_id IS NOT NULL;

-- The clock of an open timer or gym workout. Deleted when the session is finished.
CREATE TABLE open_timers (
  session_id TEXT PRIMARY KEY REFERENCES activity_sessions(id) ON DELETE CASCADE,
  running INTEGER NOT NULL CHECK (running IN (0,1)),
  active_ms INTEGER NOT NULL CHECK (active_ms >= 0),
  paused_ms INTEGER NOT NULL CHECK (paused_ms >= 0),
  -- Both clocks of the phone when the current stretch began.
  since_wall_ms INTEGER NOT NULL,
  since_mono_ms INTEGER NOT NULL,
  -- Android's boot counter at that moment, -1 when unknown. Another value means that the phone restarted.
  since_boot INTEGER NOT NULL,
  uncertain INTEGER NOT NULL DEFAULT 0 CHECK (uncertain IN (0,1)),
  rest_ends_ms INTEGER
);

-- The name of a built-in exercise is a key, which the interface translates.
CREATE TABLE exercises (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 80),
  muscle_group TEXT NOT NULL
    CHECK (muscle_group IN ('CHEST','BACK','LEGS','SHOULDERS','ARMS','CORE','FULL_BODY')),
  is_custom INTEGER NOT NULL CHECK (is_custom IN (0,1)),
  archived_at_ms INTEGER,
  created_at_ms INTEGER NOT NULL,
  updated_at_ms INTEGER NOT NULL
);

CREATE TABLE gym_routine_exercises (
  id TEXT PRIMARY KEY,
  routine_id TEXT NOT NULL REFERENCES gym_routines(id) ON DELETE CASCADE,
  exercise_id TEXT NOT NULL REFERENCES exercises(id) ON DELETE RESTRICT,
  position INTEGER NOT NULL,
  target_sets INTEGER CHECK (target_sets BETWEEN 1 AND 20),
  target_reps INTEGER CHECK (target_reps BETWEEN 1 AND 1000),
  rest_seconds INTEGER CHECK (rest_seconds BETWEEN 0 AND 900),
  UNIQUE (routine_id, position)
);

-- Targets are copied from the routine, so changing the routine does not change history.
CREATE TABLE workout_exercises (
  id TEXT PRIMARY KEY,
  session_id TEXT NOT NULL REFERENCES activity_sessions(id) ON DELETE CASCADE,
  exercise_id TEXT NOT NULL REFERENCES exercises(id) ON DELETE RESTRICT,
  position INTEGER NOT NULL,
  target_sets INTEGER CHECK (target_sets BETWEEN 1 AND 20),
  target_reps INTEGER CHECK (target_reps BETWEEN 1 AND 1000),
  rest_seconds INTEGER CHECK (rest_seconds BETWEEN 0 AND 900),
  UNIQUE (session_id, position)
);
CREATE INDEX workout_exercises_by_exercise ON workout_exercises (exercise_id);

-- Only sets that were done. No weight means that none was entered, for example with one's own body weight.
CREATE TABLE workout_sets (
  id TEXT PRIMARY KEY,
  workout_exercise_id TEXT NOT NULL REFERENCES workout_exercises(id) ON DELETE CASCADE,
  position INTEGER NOT NULL,
  reps INTEGER NOT NULL CHECK (reps BETWEEN 1 AND 1000),
  weight_g INTEGER CHECK (weight_g BETWEEN 1 AND 1000000),
  completed_at_ms INTEGER NOT NULL,
  UNIQUE (workout_exercise_id, position)
);

-- Planned workouts that the person marked as done without a record.
CREATE TABLE occurrences_done (
  schedule_id TEXT NOT NULL REFERENCES workout_schedules(id) ON DELETE CASCADE,
  original_date TEXT NOT NULL,
  done_at_ms INTEGER NOT NULL,
  PRIMARY KEY (schedule_id, original_date)
);

-- No row means: on, without quiet hours.
CREATE TABLE reminder_settings (
  id INTEGER PRIMARY KEY CHECK (id = 1),
  enabled INTEGER NOT NULL CHECK (enabled IN (0,1)),
  quiet_from TEXT,
  quiet_until TEXT,
  CHECK ((quiet_from IS NULL) = (quiet_until IS NULL))
);

-- One row for each period with the same target. Both dates are inclusive: a Monday and a Sunday.
CREATE TABLE fitness_goals (
  id TEXT PRIMARY KEY,
  kind TEXT NOT NULL CHECK (kind IN ('WEEKLY_WORKOUTS','WEEKLY_MINUTES','WEEKLY_RUN_DISTANCE')),
  target INTEGER NOT NULL CHECK (target > 0),
  paused INTEGER NOT NULL CHECK (paused IN (0,1)),
  effective_from TEXT NOT NULL,
  effective_to TEXT,
  created_at_ms INTEGER NOT NULL,
  CHECK (effective_to IS NULL OR effective_to > effective_from)
);
CREATE UNIQUE INDEX one_current_goal ON fitness_goals (kind) WHERE effective_to IS NULL;

CREATE TABLE habits (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 80),
  days_per_week INTEGER NOT NULL CHECK (days_per_week BETWEEN 1 AND 7),
  archived_at_ms INTEGER,
  created_at_ms INTEGER NOT NULL,
  updated_at_ms INTEGER NOT NULL
);

CREATE TABLE habit_days (
  habit_id TEXT NOT NULL REFERENCES habits(id) ON DELETE CASCADE,
  local_date TEXT NOT NULL,
  PRIMARY KEY (habit_id, local_date)
) WITHOUT ROWID;

INSERT INTO exercises (id, name, muscle_group, is_custom, created_at_ms, updated_at_ms) VALUES
  ('00000000-0000-4000-8000-000000000001', 'barbell-bench-press', 'CHEST', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000002', 'dumbbell-bench-press', 'CHEST', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000003', 'incline-dumbbell-press', 'CHEST', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000004', 'chest-fly', 'CHEST', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000005', 'push-up', 'CHEST', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000006', 'chest-dip', 'CHEST', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000007', 'pull-up', 'BACK', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000008', 'chin-up', 'BACK', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000009', 'lat-pulldown', 'BACK', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000010', 'seated-cable-row', 'BACK', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000011', 'barbell-row', 'BACK', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000012', 'one-arm-dumbbell-row', 'BACK', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000013', 'back-extension', 'BACK', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000014', 'back-squat', 'LEGS', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000015', 'front-squat', 'LEGS', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000016', 'goblet-squat', 'LEGS', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000017', 'bodyweight-squat', 'LEGS', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000018', 'leg-press', 'LEGS', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000019', 'lunge', 'LEGS', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000020', 'romanian-deadlift', 'LEGS', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000021', 'leg-extension', 'LEGS', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000022', 'leg-curl', 'LEGS', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000023', 'hip-thrust', 'LEGS', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000024', 'calf-raise', 'LEGS', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000025', 'overhead-press', 'SHOULDERS', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000026', 'dumbbell-shoulder-press', 'SHOULDERS', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000027', 'lateral-raise', 'SHOULDERS', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000028', 'front-raise', 'SHOULDERS', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000029', 'rear-delt-fly', 'SHOULDERS', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000030', 'face-pull', 'SHOULDERS', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000031', 'barbell-curl', 'ARMS', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000032', 'dumbbell-curl', 'ARMS', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000033', 'hammer-curl', 'ARMS', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000034', 'triceps-pushdown', 'ARMS', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000035', 'overhead-triceps-extension', 'ARMS', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000036', 'crunch', 'CORE', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000037', 'hanging-leg-raise', 'CORE', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000038', 'russian-twist', 'CORE', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000039', 'deadlift', 'FULL_BODY', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000040', 'kettlebell-swing', 'FULL_BODY', 0, 0, 0);
```

## Types

New file `crates/contracts/src/fitness.rs`, with `pub mod fitness; pub use fitness::*;` in `lib.rs`. Also:

- `CreateActivityRequest` gets a last field `occurrence: Option<OccurrenceRef>`.
- `AppEvent` in `social.rs` gets `PlanChanged` (`PLAN_CHANGED`).
- `typescript.rs` declares every type below and lists the commands. Then run `pnpm types`.

```rust
//! Personal fitness (Phase 2). These values never leave the phone.
//! Dates are `YYYY-MM-DD` and times `HH:MM`, both local. Weeks begin on Monday.

use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use crate::{ActivityDto, ActivityKind, RunState, SourceKind};

macro_rules! names {
    ($($name:ident { $($variant:ident),+ $(,)? })+) => { $(
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
        #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
        pub enum $name { $($variant),+ }
    )+ };
}

macro_rules! answers {
    ($($name:ident { $($field:ident: $ty:ty),+ $(,)? })+) => { $(
        #[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
        #[serde(rename_all = "camelCase")]
        pub struct $name { $(pub $field: $ty),+ }
    )+ };
}

/// Also used inside answers. Unknown fields are refused.
macro_rules! requests {
    ($($name:ident { $($field:ident: $ty:ty),+ $(,)? })+) => { $(
        #[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
        #[serde(rename_all = "camelCase", deny_unknown_fields)]
        pub struct $name { $(pub $field: $ty),+ }
    )+ };
}

names! {
    // What may be changed: everything; all but type and distance; title and notes; notes.
    EditScope { All, Gym, Words, Notes }
    MuscleGroup { Chest, Back, Legs, Shoulders, Arms, Core, FullBody }
    OccurrenceStatus { Planned, InProgress, Done, Skipped, Rest, Past }
    OccurrenceAction { Skip, Move, Done, Restore }
    PhonePage { Notifications, App }
    PeriodKind { Week, Month }
    ActivityRecordKind { LongestRun, FastestRun, LongestWorkout }
    GoalKind { WeeklyWorkouts, WeeklyMinutes, WeeklyRunDistance }
}

requests! {
    // One planned workout. The date is the one from the plan, also after the workout was moved.
    OccurrenceRef { schedule_id: Uuid, original_date: String }

    // F08
    ActivityRequest { id: Uuid }
    UpdateActivityRequest {
        id: Uuid,
        activity_type: ActivityKind,
        title: Option<String>,
        started_at_ms: i64,
        utc_offset_minutes: i32,
        active_ms: i64,
        distance_m: Option<f64>,
        notes: Option<String>,
    }
    TimerStartRequest {
        activity_type: ActivityKind,
        title: Option<String>,
        occurrence: Option<OccurrenceRef>,
        utc_offset_minutes: i32,
    }
    SessionRequest { session_id: Uuid }
    // `active_ms` only when the person corrected the measured time.
    SessionFinishRequest {
        session_id: Uuid,
        title: Option<String>,
        notes: Option<String>,
        active_ms: Option<i64>,
        distance_m: Option<f64>,
    }

    // F09
    ExerciseRequest { id: Uuid }
    ExerciseSaveRequest { id: Option<Uuid>, name: String, muscle_group: MuscleGroup }
    RoutineRequest { id: Uuid }
    RoutineExercise {
        exercise_id: Uuid,
        target_sets: Option<u32>,
        target_reps: Option<u32>,
        rest_seconds: Option<u32>,
    }
    RoutineSaveRequest { id: Option<Uuid>, name: String, exercises: Vec<RoutineExercise> }
    GymStartRequest {
        routine_id: Option<Uuid>,
        occurrence: Option<OccurrenceRef>,
        utc_offset_minutes: i32,
    }
    GymExerciseAddRequest { session_id: Uuid, exercise_id: Uuid }
    GymExerciseRemoveRequest { session_id: Uuid, workout_exercise_id: Uuid }
    // `set_id` is null for a new set.
    GymSetSaveRequest {
        session_id: Uuid,
        workout_exercise_id: Uuid,
        set_id: Option<Uuid>,
        reps: u32,
        weight_g: Option<i64>,
    }
    GymSetRequest { session_id: Uuid, set_id: Uuid }
    // Seconds from now. 0 ends the rest.
    GymRestRequest { session_id: Uuid, seconds: u32 }

    // F06
    // `weekdays`: 1 is Monday, 7 is Sunday. Empty means once, on the start date.
    ScheduleSaveRequest {
        id: Option<Uuid>,
        title: String,
        activity_type: ActivityKind,
        routine_id: Option<Uuid>,
        is_rest_day: bool,
        start_date: String,
        end_date: Option<String>,
        local_time: String,
        weekdays: Vec<u8>,
        planned_minutes: Option<u32>,
        reminder_minutes_before: Option<u32>,
    }
    ScheduleRequest { id: Uuid }
    PlanRequest { from_date: String, to_date: String }
    // Date and time only for MOVE. Without a time, the planned time stays.
    OccurrenceChangeRequest {
        occurrence: OccurrenceRef,
        action: OccurrenceAction,
        new_date: Option<String>,
        new_time: Option<String>,
    }

    // F07
    ReminderSettings { enabled: bool, quiet_from: Option<String>, quiet_until: Option<String> }
    PhonePageRequest { page: PhonePage }

    // F13, F14
    AnalyticsRequest { period: PeriodKind }
    GoalRequest { kind: GoalKind }
    GoalSaveRequest { kind: GoalKind, target: u32, paused: bool }
    HabitRequest { id: Uuid }
    HabitSaveRequest { id: Option<Uuid>, name: String, days_per_week: u32 }
    HabitCheckRequest { id: Uuid, date: String, done: bool }
}

answers! {
    // F08
    ActivityDetail {
        activity: ActivityDto,
        edit: EditScope,
        can_delete: bool,
        pace_s_per_km: Option<u32>,
        occurrence: Option<OccurrenceRef>,
        gym: Option<GymWorkout>,
    }
    // An open timer or gym workout. `state` is RECORDING or PAUSED. `source` is TIMER or GYM.
    ActiveSession {
        session_id: Uuid,
        source: SourceKind,
        activity_type: ActivityKind,
        title: Option<String>,
        state: RunState,
        started_at_ms: i64,
        active_ms: i64,
        time_uncertain: bool,
        occurrence: Option<OccurrenceRef>,
        gym: Option<GymWorkout>,
    }

    // F09
    // `name` is a translation key without its prefix `exercise.` unless `is_custom`.
    Exercise { id: Uuid, name: String, muscle_group: MuscleGroup, is_custom: bool }
    Routine { id: Uuid, name: String, exercises: Vec<RoutineExercise> }
    GymSet { id: Uuid, reps: u32, weight_g: Option<i64>, completed_at_ms: i64 }
    WorkoutExercise {
        id: Uuid,
        exercise: Exercise,
        target_sets: Option<u32>,
        target_reps: Option<u32>,
        rest_seconds: Option<u32>,
        sets: Vec<GymSet>,
        suggested_reps: Option<u32>,
        suggested_weight_g: Option<i64>,
    }
    GymWorkout {
        session_id: Uuid,
        is_open: bool,
        exercises: Vec<WorkoutExercise>,
        rest_ends_at_ms: Option<i64>,
    }
    RecordSet { session_id: Uuid, date: String, reps: u32, weight_g: Option<i64> }
    ExercisePoint { session_id: Uuid, date: String, sets: u32, top_reps: u32, top_weight_g: Option<i64> }
    ExerciseHistory {
        exercise: Exercise,
        heaviest: Option<RecordSet>,
        most_reps: Option<RecordSet>,
        points: Vec<ExercisePoint>,
    }

    // F06
    Schedule {
        id: Uuid,
        title: String,
        activity_type: ActivityKind,
        routine_id: Option<Uuid>,
        is_rest_day: bool,
        start_date: String,
        end_date: Option<String>,
        local_time: String,
        weekdays: Vec<u8>,
        planned_minutes: Option<u32>,
        reminder_minutes_before: Option<u32>,
    }
    PlannedWorkout {
        occurrence: OccurrenceRef,
        title: String,
        activity_type: ActivityKind,
        routine_id: Option<Uuid>,
        date: String,
        local_time: String,
        planned_minutes: Option<u32>,
        is_moved: bool,
        status: OccurrenceStatus,
        session_id: Option<Uuid>,
    }
    PlanDay { date: String, rest_schedule_id: Option<Uuid>, workouts: Vec<PlannedWorkout> }
    Plan { today: String, days: Vec<PlanDay> }

    // F07
    ReminderStatus {
        settings: ReminderSettings,
        allowed: bool,
        background_restricted: bool,
        next_at_ms: Option<i64>,
    }

    // F13
    // `distance_m` is null when no workout of the period has one.
    PeriodTotals {
        from_date: String,
        to_date: String,
        workouts: u32,
        active_ms: i64,
        distance_m: Option<f64>,
        without_distance: u32,
    }
    TypeTotals { activity_type: ActivityKind, workouts: u32, active_ms: i64, distance_m: Option<f64> }
    // Value: metres, seconds per kilometre, or active milliseconds.
    ActivityRecord { kind: ActivityRecordKind, session_id: Uuid, date: String, value: f64 }
    StrengthRecord { exercise: Exercise, heaviest: Option<RecordSet>, most_reps: Option<RecordSet> }
    Analytics {
        periods: Vec<PeriodTotals>,
        types: Vec<TypeTotals>,
        weeks_in_a_row: u32,
        best_weeks_in_a_row: u32,
        records: Vec<ActivityRecord>,
        strength: Vec<StrengthRecord>,
    }

    // F14
    // `target` is null in weeks before the goal existed. `value`: workouts, minutes or metres.
    GoalWeek {
        week_start: String,
        value: i64,
        without_distance: u32,
        target: Option<u32>,
        paused: bool,
        reached: bool,
    }
    Goal { kind: GoalKind, target: u32, paused: bool, weeks: Vec<GoalWeek> }
    HabitWeek { week_start: String, days: u32 }
    Habit {
        id: Uuid,
        name: String,
        days_per_week: u32,
        checked_dates: Vec<String>,
        weeks: Vec<HabitWeek>,
    }
    Goals { today: String, goals: Vec<Goal>, habits: Vec<Habit> }
}
```

## Commands

`activity_create` and `activity_list` exist. Add to `commands!`:

```rust
"activity_get": ActivityRequest => ActivityDetail,
"activity_update": UpdateActivityRequest => ActivityDetail,
"activity_delete": ActivityRequest => (),
"session_current": () => Option<ActiveSession>,
"timer_start": TimerStartRequest => ActiveSession,
"session_pause": SessionRequest => ActiveSession,
"session_resume": SessionRequest => ActiveSession,
"session_finish": SessionFinishRequest => ActivityDetail,
"session_discard": SessionRequest => (),
"exercise_list": () => Vec<Exercise>,
"exercise_save": ExerciseSaveRequest => Exercise,
"exercise_archive": ExerciseRequest => (),
"exercise_history": ExerciseRequest => ExerciseHistory,
"routine_list": () => Vec<Routine>,
"routine_save": RoutineSaveRequest => Routine,
"routine_archive": RoutineRequest => (),
"gym_start": GymStartRequest => ActiveSession,
"gym_exercise_add": GymExerciseAddRequest => GymWorkout,
"gym_exercise_remove": GymExerciseRemoveRequest => GymWorkout,
"gym_set_save": GymSetSaveRequest => GymWorkout,
"gym_set_delete": GymSetRequest => GymWorkout,
"gym_rest": GymRestRequest => GymWorkout,
"schedule_get": ScheduleRequest => Schedule,
"schedule_save": ScheduleSaveRequest => Schedule,
"schedule_end": ScheduleRequest => (),
"plan_get": PlanRequest => Plan,
"occurrence_change": OccurrenceChangeRequest => (),
"reminder_status": () => ReminderStatus,
"reminder_update": ReminderSettings => ReminderStatus,
"reminder_ask_permission": () => ReminderStatus,
"phone_page_open": PhonePageRequest => (),
"analytics_get": AnalyticsRequest => Analytics,
"goal_list": () => Goals,
"goal_save": GoalSaveRequest => Goals,
"goal_end": GoalRequest => Goals,
"habit_save": HabitSaveRequest => Goals,
"habit_archive": HabitRequest => Goals,
"habit_check": HabitCheckRequest => Goals,
```

All need a signed-in person (`core.signed_in()`), which works offline.

For each command there is one function in `mobile-core` with the same name, so the shell can be written at the same time:

```rust
// clock.rs. The zone is TimeZone::system() in the app.
// boot_count is Android's Settings.Global.BOOT_COUNT, or -1 when it cannot be read.
pub struct Now { pub wall_ms: i64, pub mono_ms: u64, pub boot_count: i64, pub zone: jiff::tz::TimeZone }
impl Now { pub fn read(clock: &dyn Clock, boot_count: i64, zone: jiff::tz::TimeZone) -> Self }

pub async fn command_name(storage: &Storage, now: &Now, request: Request) -> Result<Answer, CoreError>;
```

A command without a request has no third argument. The shell reads the boot count once at start with `bootCount`, because it cannot change while the process lives. The JNI functions pass -1: they read no timer.

| Module in `crates/mobile-core/src` | Functions |
|---|---|
| `activities.rs` | `activity_create`, `activity_get`, `activity_update`, `activity_delete` |
| `workouts.rs` | `session_*`, `timer_start`, `gym_start` |
| `gym.rs` | `exercise_*`, `routine_*`, `gym_exercise_*`, `gym_set_*`, `gym_rest` |
| `plans.rs` | `schedule_*`, `plan_get`, `occurrence_change` |
| `reminders.rs` | see [Reminders](#reminders-f07) |
| `progress.rs` | `analytics_get` |
| `goals.rs` | `goal_*`, `habit_*` |

Every change is one transaction. Nothing is kept in memory between calls, so recovery needs no extra code. `Storage::list_activities` stays; `Storage::create_activity` stays for tests.

New calculations without a database go to `crates/domain/src`: `stopwatch.rs`, `gym.rs`, `progress.rs`, and more in `schedule.rs` and `activity.rs`.

**After a change the shell does this:**

| After | The shell |
|---|---|
| `schedule_save`, `schedule_end`, `occurrence_change`, `reminder_update`, `activity_create`, `activity_delete`, `timer_start`, `gym_start`, `session_finish`, `session_discard`, `routine_archive` | Calls `reminders::rebuild` and `alarmsReplace`. A failure is logged and does not fail the command |
| `gym_set_save` with a new set, `gym_rest` | `restShow` with the remaining seconds when `restEndsAtMs` is in the future, otherwise `restHide` |
| `session_finish`, `session_discard`, `account_closed` | `restHide` |
| `reminder_ask_permission` | Asks for the notification permission, then answers |
| `gym_start`, only after it succeeded | Asks for the notification permission, for the rest countdown. The answer of the command does not wait for it, and a refusal changes nothing |

## Rules

### Errors

| Field and reason | When |
|---|---|
| `CONFLICT` `activity`/`open` | Something is already open. `run_start` uses this too, instead of a conflict without a field |
| `CONFLICT` `source`/`locked` | A value of a measured or imported activity was changed |
| `CONFLICT` `source`/`imported` | An imported activity was to be deleted. Phase 3 removes this error and allows it |
| `CONFLICT` `occurrence`/`done` | Skipping or moving a workout that is done or in progress, or RESTORE for one with a linked record |
| `CONFLICT` `schedule`/`past` | Changing a single plan whose day has passed, or a plan that ended before yesterday |
| `VALIDATION` `activeMs`/`tooShort`, `startedAt`/`inFuture` | Manual activity under 1 minute, or starting more than 5 minutes from now |
| `VALIDATION` `<field>`/`required`, `tooLong`, `outOfRange`, `invalid`, `limit` | Text, numbers, dates and counts below |

An unknown ID is `NOT_FOUND`.

### Activities (F08)

- Every value goes through `Activity::new`. The two extra checks for manual entries are `activity::check_entry(&NewActivity, now_ms)`, because imports do not use them.
- `EditScope`: MANUAL and TIMER are `ALL`; GYM is `GYM`; GPS is `WORDS`; HEALTH_CONNECT is `NOTES`, because an import replaces the title. A request always holds all values. One that is not in scope and differs from the stored value, the UTC offset included, gives `source`/`locked`. For `WORDS` and `NOTES`, only title and notes are validated and written; times stay untouched, because a run with a long pause may be older than the 48-hour limit allows.
- An update computes the end: start + new active time + the pauses it had (old end − old start − old active time).
- **Offset**: `ActivityEdit` shows and reads date and time in the stored offset of the record. While neither was touched, it sends the stored `startedAtMs` and `utcOffsetMinutes` unchanged. A new record uses the offset that the phone's zone has at the chosen date and time, not today's. A changed time does the same if the stored offset is the one of the phone's zone at the stored start; otherwise the record was made in another zone and keeps its offset.
- `can_delete` is false only for HEALTH_CONNECT. From Phase 3 on it is true for these too (H11 there), because only then does a deleted import stay deleted. Deleting an activity that replaced an imported one makes the import count again (the foreign key does this).
- Create, update and finish call `resolve_overlap` from `health.rs` in the same transaction, so that an imported copy is not counted twice. `is_same_activity` in `domain/health.rs` gets one more condition: at least one of the two is HEALTH_CONNECT (Q15). No old row needs repair, because until now only an import called `resolve_overlap`, and an import never replaces an own record.
- Pace is `average_pace_s_per_km`, for RUNNING, WALKING and CYCLING only.
- An `occurrence` in a request must exist in the plan, otherwise `NOT_FOUND`. Linking removes a "skip" for that date.

### Timer and gym workout (F08, F09)

`stopwatch.rs`: `Stopwatch { running, active_ms, paused_ms, since_wall_ms, since_mono_ms, since_boot, uncertain }`.

1. The current stretch is measured with the monotonic clock: `mono − since_mono`. It includes sleep and ignores changes of the time of day.
2. If both boot counts are known and differ, or `mono < since_mono`, the phone restarted. The second check alone is not enough: a timer from minute 5 after one start, read at minute 10 after the next, would lose the hours in between. The stretch is then `max(0, wall − since_wall)`, and `uncertain` becomes true.
3. If the two clocks differ by more than 5 minutes over the stretch, `uncertain` becomes true. The monotonic value is kept.
4. `session_current` and every command first apply 1 to 3. When `uncertain` changes from false to true, or after a restart, the stretch is added to its total and a new one begins now, and this is saved.
5. Pause and resume add the stretch to active or paused time. Pausing a paused session, or resuming a running one, changes nothing and answers with the state.
6. On finish, a pause at the end is left out. End = start + active + paused. With `activeMs` in the request, that value replaces the measured one; it must be 0 to 48 hours, and the pauses are cut so that the whole is at most 48 hours. Without it, more than 48 hours gives `endedAt`/`tooLong`, and the person enters the time.

`status` is RECORDING or PAUSED while open, never INTERRUPTED. `active_ms` and `ended_at_ms` of `activity_sessions` stay empty until the finish. Finishing deletes the row in `open_timers`; discarding deletes the session. Finishing an ID that is already completed answers with its detail, so a lost answer does no harm. `RunService` ignores these sessions, because they have no row in `running_sessions`.

Both a timer and a gym workout can be paused.

A distance in `session_finish` is accepted for all types except GYM.

### Gym (F09)

- Names: 1 to 80 characters after trimming. Own exercises can be changed and archived, built-in ones cannot (`NOT_FOUND`). Archived exercises and routines leave the lists and stay in history. A routine that contains an archived exercise still shows it.
- `exercise_list` holds built-in and own exercises. The interface translates, sorts and filters.
- A routine has 1 to 30 exercises in the order of the list, and the same exercise may appear twice. Saving replaces its rows. `routine_archive` also clears `routine_id` in plans.
- `gym_start` with a routine copies its exercises, targets and rest times, and the routine's name as title. Without one it starts empty. An exercise that is added later goes to the end, without targets.
- Limits: 30 exercises in a workout, 100 sets for an exercise. Repetitions 1 to 1,000; weight 1 g to 1,000 kg, or none; targets 1 to 20 sets; rest 0 to 900 s.
- A set is saved when the person marks it as done. It can be changed or deleted later, also after the workout is finished. The exercise and set commands accept open and completed GYM sessions; `gym_rest` only an open one.
- **Suggestion** for the next set, where n sets are done: the values of set n+1 from the last completed workout with that exercise; otherwise the last set of this workout; otherwise the target repetitions without a weight. For a completed session both suggestions are null.
- **Rest**: a new set in an open workout sets `rest_ends_ms` to now + rest time. No rest time means 90 s, and 0 means no rest. `gym_rest` sets it to now + seconds, and 0 clears it. `gym.rs` accepts 0 to 900 seconds, else `seconds`/`outOfRange`. An end in the past is answered as null.
- Finishing removes exercises without sets. A workout without any set may be finished.
- **Heaviest set**: most weight, then most repetitions, then the earliest. **Most repetitions**: only among sets without a weight, then the earliest. Only completed sessions count. History has the last 20 workouts, oldest first; `top_*` is the heaviest set, or the one with most repetitions when none has a weight.

### Plan (F06)

- A plan is one row in `workout_schedules`. Title 1 to 100 characters; empty for a rest day. `planned_minutes` 1 to 1,440, `reminder_minutes_before` 0 to 1,440. At most 50 plans that have not ended. A new plan starts today or later.
- `Schedule::occurrences(from, to)` in the domain gives original date, date, time and whether it was moved. `reminders` uses it too, so there is one rule.
- **Kept dates**: an original date with a linked session or a row in `occurrences_done` always occurs in its plan, also outside its days and its end. `Schedule` gets `kept: Vec<Date>` for this, filled from both tables. So no change of a plan can remove a workout that is done or in progress. Deleting the record or undoing the mark ends it.
- **Rest day**: a date is a rest day if a rest plan occurs on it. Workouts on it have the status REST and no reminder, except one that was moved there on purpose.
- **Status**, first match wins: linked open session IN_PROGRESS; linked completed session or a row in `occurrences_done` DONE; skipped SKIPPED; rest day REST; before today PAST; otherwise PLANNED.
- `plan_get` covers 1 to 42 days, else `toDate`/`outOfRange`. Workouts are ordered by time, then title. A moved workout appears only on its new date.
- `occurrence_change`:
  - SKIP: also allowed for a rest plan, which removes that single rest day.
  - MOVE: new date from today to 365 days ahead, not for rest plans. Moving again replaces the first move.
  - DONE: not for a rest plan or a date after today (`occurrence`/`invalid`). Repeating is harmless.
  - RESTORE: removes skip, move and done mark. With a linked record it is refused (`occurrence`/`done`), and the screen does not offer it.
- `schedule_save` with an ID:
  - A plan that has not started, or a single plan of today or later, is changed in place.
  - A single plan of an earlier day, or a repeating plan that ended before yesterday, gives `schedule`/`past`.
  - `endDate` before `startDate` always gives `endDate`/`outOfRange`. So does, for a plan that has begun, one before yesterday: a plan is not shortened backwards.
  - A repeating plan that started before today is changed in place when only `endDate`, `plannedMinutes` or `reminderMinutesBefore` differ; a `startDate` of today or earlier counts as unchanged. Otherwise it is split: the old plan ends yesterday, and a new plan with a new ID starts at the later of today and `startDate`. With empty `weekdays` (once), `startDate` must be today or later, else `startDate`/`outOfRange`. `endDate` must not be before the new start. The form shows today as the start of a repeating plan that has begun.
  - At a split, moves, skips, done marks, links and rows of `scheduled_notifications` with an original date of today or later go to the new plan if that date occurs there. The rows keep their `alarm_id`, so a reminder on the screen or a snoozed one goes on.
  - In both cases, moves, skips and notification rows of a date from today on that no longer occurs are removed. A kept date that does not occur in the new plan stays in the old one, with its move. **Saving or ending never removes a mark, skip, move or link of an original date before today**; the one exception is the open move named under `schedule_end`.
- `schedule_end`: a plan with neither an occurrence before today nor a kept date is deleted. Otherwise it ends yesterday, and kept dates stay. An earlier workout that was moved to today or later and is not kept becomes skipped.

### Reminders (F07)

```rust
pub struct Alarms { pub alarms: Vec<Alarm>, pub refresh_daily: bool }
pub async fn rebuild(storage: &Storage, now: &Now) -> Result<Alarms, CoreError>;      // reads quiet hours itself
pub async fn show(storage: &Storage, now: &Now, alarm_id: i64) -> Result<Option<Shown>, CoreError>;
pub struct Shown { pub title: String, pub local_time: String }
pub enum ReminderAnswer { Snooze, Skip, Done }
pub async fn answer(storage: &Storage, now: &Now, alarm_id: i64, answer: ReminderAnswer) -> Result<Alarms, CoreError>;
pub async fn settings(storage: &Storage, now: &Now) -> Result<(ReminderSettings, Option<i64>), CoreError>;  // next reminder
pub async fn reminder_update(storage: &Storage, now: &Now, request: ReminderSettings) -> Result<(), CoreError>;
```

- `rebuild` keeps its 14 days and its look-back of 60 minutes. It leaves out workouts that are IN_PROGRESS, DONE, SKIPPED or REST ("settled" below). A workout from just before midnight stays in. Turned off, it answers with an empty list. It returns the first 100 by time in state SCHEDULED or SNOOZED.
- `refresh_daily` is true while reminders are on and any plan with a reminder has not ended. Android then sets the daily alarm even when the list is empty. Today it does so only with a list, so a plan that starts in three weeks would never remind anybody.
- States in `scheduled_notifications`:

| State | Set by | `rebuild` |
|---|---|---|
| SCHEDULED | `rebuild` | Replaced by the new calculation |
| SHOWN | `show` | Kept for 7 days so that its buttons work. Becomes SCHEDULED again only if the new time is in the future |
| SNOOZED | `answer(Snooze)`, `fire_at_ms` = now + 15 minutes, any number of times, quiet hours ignored | Kept while the workout is not settled and the time is less than 60 minutes ago, otherwise deleted |

- `show` answers `None` when the alarm is unknown, the occurrence no longer exists in the plan, the workout is settled, or it is PAST; then nothing is shown. Two exceptions for PAST: the workout began less than 60 minutes ago, or the reminder was snoozed.
- `answer(Skip)` and `answer(Done)` do the same as `occurrence_change`. A workout that is already done or in progress stays so, without an error. An unknown alarm, or an occurrence that no longer exists in the plan, gives `NOT_FOUND`.
- Quiet hours: both times or neither, and different, else `quietHours`/`invalid`. A reminder in quiet hours moves to their end. If that is on a later local date than the workout, it is left out: "Time for your workout" the morning after helps nobody. Example: workout 23:00, reminder 22:30, quiet from 22:00 to 07:00 gives none; workout at 06:30, reminder at 06:00 comes at 07:00.
- `core.plan_changed()` raises a new counter in `Changes`. The JNI functions call it after an answer, and the page receives `PLAN_CHANGED`.

### Progress (F13)

- Only sessions that are COMPLETED and have no `superseded_by` count. They belong to the day in `local_date`.
- 12 weeks or 12 months, oldest first, the last one is the current one. `types` is for the current period, longest time first.
- `without_distance` counts RUNNING, WALKING, CYCLING and SWIMMING sessions without a distance.
- **Weeks in a row**: walk back from the current week over weeks with at least one workout. An empty current week is passed over. `best_weeks_in_a_row` is the longest such row ever.
- **Records**: the longest run; the fastest average pace of runs of at least 1 km, leaving out any faster than 12.5 m/s as in `RecorderLimits`; the longest active time. Ties: the earliest. A record without data is left out.
- **Strength**: the 10 exercises with the most sets in the last 84 days, with both records over all time.

### Goals and habits (F14)

- Targets: 1 to 21 workouts, 10 to 5,000 minutes, 1,000 to 500,000 metres. At most one current goal of each kind.
- `goal_save` applies to the current week. If the current row began this Monday it is changed in place. Otherwise it is closed last Sunday and a new row begins this Monday. Pausing is a save with `paused: true`.
- `goal_end` closes the row last Sunday, or deletes it if it began this week.
- Each goal shows 8 weeks. `reached` is true when `value >= target` and the week is not paused. Minutes are whole minutes of the sum. Run distance adds known distances of RUNNING, in whole metres.
- Habits: name 1 to 80 characters, 1 to 7 days a week, at most 20. A day can be ticked or cleared for today and the 6 days before; repeating is harmless. `checked_dates` covers these 7 days, `weeks` the last 8.

## Android

Kotlin only shows, schedules and reports. Plugin commands (Rust in `plugins/android-platform/src/lib.rs`):

| Command | Request | Answer |
|---|---|---|
| `alarmsReplace` | `{ alarms: [{ alarmId, fireAtMs }], refreshDaily }` | none |
| `reminderState` | none | `{ allowed, backgroundRestricted }` |
| `phonePageOpen` | `{ page: "NOTIFICATIONS" \| "APP" }` | none |
| `bootCount` | none | `{ count }`, from `Settings.Global.BOOT_COUNT` (API 24, no permission), -1 when it cannot be read |
| `restShow` | `{ seconds }`, 1 to 900 | none |
| `restHide` | none | none |

The Rust handles are `alarms_replace(&[AlarmEntry], bool)`, `reminder_state() -> ReminderState { allowed, background_restricted }`, `phone_page_open(&str)`, `boot_count() -> i64`, `rest_show(u32)` and `rest_hide()`.

JNI functions in `CoreBridge`, each on a worker thread:

| Function | `ok` |
|---|---|
| `remindersRebuild(dir, zone)` | `{ "alarms": [...], "refreshDaily": bool }` |
| `reminderShow(dir, zone, alarmId)` | `{ "reminder": { "title", "localTime" } }`, or `{ "reminder": null }` |
| `reminderAnswer(dir, zone, alarmId, answer)` | As `remindersRebuild`. `answer`: `SNOOZE`, `SKIP`, `DONE` |

`alarmId` is passed as text. The functions use `core.account()` only and wait for no lock of the core, because Kotlin can call them while Rust waits for `alarmsReplace`. Without an account: an empty list, or null.

**Reminder notification**

- `deliver` and the overdue part of `replace` run on a worker thread and call `reminderShow`. Null: show nothing. An error: show the neutral notification without buttons.
- Unlocked: title "Time for your workout", text "{title} · {localTime}". Visibility private, with a public version that has only the title.
- Buttons, each a broadcast to a new receiver `ReminderAnswerReceiver` that is not exported: "In 15 minutes", "Skip", "Done". After success the notification is removed and the alarms are replaced. After `NOT_FOUND` it is only removed. After another error it stays, so the person can try again.
- `allowed` is false when notifications of the app or the channel `reminders` are off. `backgroundRestricted` is `ActivityManager.isBackgroundRestricted()`.
- `phonePageOpen`: `ACTION_APP_NOTIFICATION_SETTINGS`, or `ACTION_APPLICATION_DETAILS_SETTINGS` for the battery choices. The app does not ask to be exempt from battery optimization, because Google Play limits that permission.

**Rest notification** (new file `RestTimer.kt`)

- `restShow` replaces an earlier rest. It shows a silent notification (channel `rest_running`, low importance) with a countdown drawn by Android (`setUsesChronometer`, `setChronometerCountDown`, `setWhen`).
- It sets `setExact(ELAPSED_REALTIME_WAKEUP, …, OnAlarmListener)` and `setAndAllowWhileIdle` with a broadcast for the same time. The first to arrive replaces the countdown with "Rest is over" on the channel `rest_over` (high importance, vibration), and cancels the other. That notification goes away after 60 s.
- An alarm that arrives more than 10 minutes late only removes the countdown. Kotlin needs no own rule for the length, because Rust limits it.
- Neither text contains an exercise or a weight, so both may be shown on a locked screen.

| Text | English | Vietnamese |
|---|---|---|
| Snooze button | In 15 minutes | 15 phút nữa |
| Skip button | Skip | Bỏ qua |
| Done button | Done | Đã tập |
| Channel `rest_running` | Rest countdown | Đếm giờ nghỉ |
| Channel `rest_over` | End of rest | Hết giờ nghỉ |
| Countdown | Rest | Đang nghỉ |
| End | Rest is over | Hết giờ nghỉ |

## Screens

New routes in `router.svelte.ts`. `id: null` means new.

| Route | Screen | Content |
|---|---|---|
| tab `activity` | `Activity.svelte` | Below |
| `session` | `Session.svelte` | The open timer or gym workout, and finishing it |
| `activities` | `Activities.svelte` | All records in pages |
| `activity-view {id}` | `ActivityView.svelte` | One record; sets for a gym workout |
| `activity-edit {id, occurrence?}` | `ActivityEdit.svelte` | Add or change. With an occurrence, type, title, date, time and minutes are filled in from the plan |
| `timer-start` | `TimerStart.svelte` | Type and optional title |
| `routines`, `routine-edit {id}` | `Routines.svelte`, `RoutineEdit.svelte` | Start, make, change, archive |
| `exercises {pick?}`, `exercise {id}` | `Exercises.svelte`, `ExerciseView.svelte` | Search, groups, own exercises; records and chart |
| `plan`, `plan-edit {id, date?, rest?}` | `Plan.svelte`, `PlanEdit.svelte` | Week and month |
| `reminders` | `Reminders.svelte` | Settings and help |
| `progress` | `Progress.svelte` | Totals, charts, records |
| `goals` | `Goals.svelte` | Goals and habits |
| `run`, `health` | `RunScreen.svelte`, `HealthScreen.svelte` | The existing `Run.svelte` and `Health.svelte` |

**Every screen** has loading, empty, error with "Try again", and content. Forms keep the typed text after an error. Deleting, discarding, archiving and ending ask first. Screens ask again when the app comes back to the front, and on `PLAN_CHANGED`.

**Activity tab**, from top to bottom:

1. The open run, timer or gym workout with its time, and "Continue". Hidden without one.
2. Today: each planned workout with time, title and status in words, and "Start", "Done", "More". "More" is the same here and in Plan: "Skip", "Move"; "Add a record" for a workout up to today without a linked record and not on a rest day, which opens `activity-edit` with the occurrence; "Undo" when it is skipped, moved or marked as done and has no linked record. With a linked record there are no such entries, only "Open the record", or "Continue" while it is open. "Start" opens a gym workout for GYM and a timer for other types. On a rest day: "Rest day". Empty: "Nothing planned today" and "Make a plan".
3. "Gym workout", "Timer", "Add a past activity". The first two are replaced by a sentence while something is open.
4. This week: workouts, time, and each goal as "2 of 3 workouts".
5. Links: Plan, Routines, Exercises, Progress, Goals and habits, Reminders, Run with GPS (trial), Health Connect.
6. The last 5 records and "All activities".

**Session**

- The page counts the seconds itself from `activeMs` and `performance.now()`, and asks Rust again when it comes to the front. TalkBack does not read each second.
- Timer and gym: time, "Pause" or "Resume", "Finish", "Discard".
- Gym, below that: for each exercise its done sets, then one row for the next set with "Repetitions" and "Weight (kg)", filled with the suggestion, and "Set done". A tap on a done set opens it for changing or deleting. "Add exercise" opens `exercises` with `pick`. During a rest a bar shows the remaining time, "+30 s" (at most up to 900 s) and "End rest".
- Weight accepts a comma or a point and up to 3 decimals. The page turns kilograms into whole grams; Rust checks the range. An empty field means no weight.
- Finish: title, notes, distance except for GYM, and "Correct the time", which is open from the start when `timeUncertain` or after 12 hours. "Save" replaces the screen with `activity-view`. Publishing is not offered.

**Plan**

- "Week" or "Month", previous, next, "Today". Week: seven days as a list with their workouts. Month: a grid that starts on Monday; each day has its number and one mark each for planned, done and rest, and is at least 48 px high. Its label says all of it in words. A chosen day shows its workouts below.
- The marks differ in shape: ring planned, filled circle done, short line rest.
- Edit: workout or rest day, title, type, routine (for GYM), days of the week or once, start, optional end, time, minutes, reminder (none, at the time, 15, 30, 60 minutes, 1 day before). Under a repeating plan: "Changes apply from today. Past days stay as they are."
- After saving with a reminder while notifications are not allowed: explain, then ask Android. After a refusal the plan stays saved, and a note with "Open phone settings" appears.

**Reminders**: switch, quiet hours with the sentence about the next day, next reminder. When not allowed or restricted, a note and the button to the right phone page. Always: "Reminders arrive around the chosen time, sometimes 10 minutes later." And: "Some phones stop apps to save battery. If reminders do not arrive, allow background use for FitnessCircle in the phone settings."

**Charts** (`lib/components/BarChart.svelte`, plain SVG, no library)

- Props: `title`, `bars: { label, longLabel, value: number | null, text }[]`, `target?`. Used for workouts, minutes, distance, exercise history and goal weeks. One value per chart.
- Bars start at zero. The scale ends at the largest value or target. The last bar uses `accent`, the others `control`. A target is a dashed line in `ink` with a text label.
- A missing value has no bar and the text "Not available"; zero has a line at the base. The difference is also in the table.
- The SVG has `role="img"` and a sentence as its label: title, last value, highest value. Below it, "Show as table" opens a real table with every value. Nothing needs color, touch or hover.

**Progress**: "Weeks" or "Months"; three charts; weeks in a row; time by type; records; strength. Without records: "Your progress appears here after the first activity." An ended streak is shown only as the present number, without a comment.

**Goals**: a card for each kind with the present week, the last 8 weeks, change, pause and end. A paused week says "Paused". A missed week says only its value. Habits: 7 ticks for the last 7 days and "3 of 4 days this week".

### Texts

The remaining labels follow the words on this page. All texts are in `lib/i18n/{fields,activity}.ts` and the new `gym.ts`, `plan.ts` and `progress.ts`.

| English | Vietnamese |
|---|---|
| Your activity stays on this phone. If you lose the phone, these records are lost too. | Dữ liệu tập luyện chỉ nằm trên điện thoại này. Nếu mất điện thoại, dữ liệu này cũng mất. |
| Today / Nothing planned today / Make a plan | Hôm nay / Hôm nay chưa có lịch tập / Lập lịch tập |
| Gym workout / Timer / Add a past activity | Tập gym / Bấm giờ / Thêm buổi đã tập |
| Finish or discard what is open before you start something new. | Hãy kết thúc hoặc bỏ buổi đang mở trước khi bắt đầu buổi mới. |
| Planned / In progress / Done / Skipped / Rest day / No record | Đã lên lịch / Đang tập / Đã tập / Đã bỏ qua / Ngày nghỉ / Chưa ghi lại |
| The phone restarted or its clock changed. Check the time before you save. | Điện thoại đã khởi động lại hoặc đổi giờ. Hãy kiểm tra thời gian tập trước khi lưu. |
| Discard this workout? Everything recorded in it is deleted. This cannot be undone. | Bỏ buổi tập này? Mọi thứ đã ghi sẽ bị xóa và không lấy lại được. |
| Repetitions / Weight (kg) / Set done | Số lần / Mức tạ (kg) / Xong hiệp |
| Rest / End rest | Nghỉ / Hết nghỉ |
| Chest, Back, Legs, Shoulders, Arms, Core, Full body | Ngực, Lưng, Chân, Vai, Tay, Bụng, Toàn thân |
| Changes apply from today. Past days stay as they are. | Thay đổi có hiệu lực từ hôm nay. Những ngày đã qua giữ nguyên. |
| Reminders arrive around the chosen time, sometimes 10 minutes later. | Lời nhắc đến vào khoảng giờ bạn chọn, có khi trễ 10 phút. |
| Some phones stop apps to save battery. If reminders do not arrive, allow background use for FitnessCircle in the phone settings. | Một số điện thoại tự tắt ứng dụng để tiết kiệm pin. Nếu không nhận được lời nhắc, hãy cho phép FitnessCircle chạy nền trong cài đặt điện thoại. |
| A reminder is left out if quiet hours would move it to the next day. | Nếu giờ yên lặng đẩy lời nhắc sang hôm sau thì sẽ không nhắc. |
| Add a record / Undo / Open the record | Thêm buổi đã tập / Hoàn tác / Mở buổi đã ghi |
| `seconds.outOfRange`: A rest can last at most 15 minutes. | Thời gian nghỉ dài nhất 15 phút. |
| `endDate.outOfRange`: The end is too early. | Ngày kết thúc quá sớm. |
| `startDate.outOfRange`: Choose today or a later day. | Hãy chọn hôm nay hoặc ngày sau đó. |
| Notifications are off. Your plan is saved, but no reminder will appear. | Thông báo đang tắt. Lịch tập đã được lưu nhưng sẽ không có lời nhắc. |
| Your progress appears here after the first activity. | Tiến bộ của bạn sẽ hiện ở đây sau buổi tập đầu tiên. |
| Weeks in a row with a workout | Số tuần liên tiếp có tập |
| {count} activities have no distance and are not in this sum. | {count} buổi không có quãng đường nên không được cộng vào đây. |
| `activity.open`: Something is already open. Finish or discard it first. | Đang có một buổi chưa kết thúc. Hãy kết thúc hoặc bỏ buổi đó trước. |
| `source.locked`: This was measured or imported, so it cannot be changed here. | Số liệu này được đo hoặc nhập từ ứng dụng khác nên không sửa được ở đây. |
| `source.imported` (only until Phase 3): Delete this in the app it came from. | Hãy xóa buổi này trong ứng dụng đã ghi nó. |
| `occurrence.done`: This workout is already done or in progress. | Buổi này đã tập hoặc đang tập. |
| `schedule.past`: This plan is over. Make a new one. | Lịch này đã qua. Hãy tạo lịch mới. |
| `activeMs.tooShort`: Enter at least 1 minute. | Hãy nhập ít nhất 1 phút. |
| `startedAt.inFuture`: The start is in the future. | Giờ bắt đầu ở tương lai. |
| `endedAt.tooLong`: An activity can last at most 48 hours. Correct the time. | Một buổi dài nhất 48 giờ. Hãy sửa lại thời gian. |
| `quietHours.invalid`: Choose two different times. | Hãy chọn hai giờ khác nhau. |

### Built-in exercises

40 plain names, written for this app. The interface key is `exercise.<key>`. A frontend test reads the migration and fails when a key has no text.

| Key | Group | English | Vietnamese |
|---|---|---|---|
| `barbell-bench-press` | CHEST | Barbell bench press | Đẩy ngực với thanh đòn |
| `dumbbell-bench-press` | CHEST | Dumbbell bench press | Đẩy ngực với tạ đơn |
| `incline-dumbbell-press` | CHEST | Incline dumbbell press | Đẩy ngực trên với tạ đơn |
| `chest-fly` | CHEST | Chest fly | Ép ngực |
| `push-up` | CHEST | Push-up | Hít đất |
| `chest-dip` | CHEST | Dip | Chống xà kép |
| `pull-up` | BACK | Pull-up | Lên xà, lòng bàn tay hướng ra |
| `chin-up` | BACK | Chin-up | Lên xà, lòng bàn tay hướng vào |
| `lat-pulldown` | BACK | Lat pulldown | Kéo cáp từ trên xuống |
| `seated-cable-row` | BACK | Seated cable row | Ngồi kéo cáp |
| `barbell-row` | BACK | Barbell row | Kéo thanh đòn về bụng |
| `one-arm-dumbbell-row` | BACK | One-arm dumbbell row | Kéo tạ đơn một tay |
| `back-extension` | BACK | Back extension | Ngửa lưng trên ghế |
| `back-squat` | LEGS | Barbell squat | Gánh tạ ngồi xuống |
| `front-squat` | LEGS | Front squat | Gánh tạ trước ngực |
| `goblet-squat` | LEGS | Goblet squat | Ôm tạ ngồi xuống |
| `bodyweight-squat` | LEGS | Bodyweight squat | Đứng lên ngồi xuống |
| `leg-press` | LEGS | Leg press | Đạp chân trên máy |
| `lunge` | LEGS | Lunge | Bước chùng chân |
| `romanian-deadlift` | LEGS | Romanian deadlift | Gập hông kéo tạ |
| `leg-extension` | LEGS | Leg extension | Đá chân trước trên máy |
| `leg-curl` | LEGS | Leg curl | Móc chân sau trên máy |
| `hip-thrust` | LEGS | Hip thrust | Đẩy hông |
| `calf-raise` | LEGS | Calf raise | Nhón gót |
| `overhead-press` | SHOULDERS | Barbell overhead press | Đẩy vai với thanh đòn |
| `dumbbell-shoulder-press` | SHOULDERS | Dumbbell shoulder press | Đẩy vai với tạ đơn |
| `lateral-raise` | SHOULDERS | Lateral raise | Nâng tạ sang ngang |
| `front-raise` | SHOULDERS | Front raise | Nâng tạ ra trước |
| `rear-delt-fly` | SHOULDERS | Rear shoulder fly | Dang tay vai sau |
| `face-pull` | SHOULDERS | Face pull | Kéo cáp về mặt |
| `barbell-curl` | ARMS | Barbell curl | Cuốn tay trước với thanh đòn |
| `dumbbell-curl` | ARMS | Dumbbell curl | Cuốn tay trước với tạ đơn |
| `hammer-curl` | ARMS | Hammer curl | Cuốn tạ kiểu cầm búa |
| `triceps-pushdown` | ARMS | Triceps pushdown | Nhấn cáp tay sau |
| `overhead-triceps-extension` | ARMS | Overhead triceps extension | Duỗi tay sau qua đầu |
| `crunch` | CORE | Crunch | Gập bụng |
| `hanging-leg-raise` | CORE | Hanging leg raise | Treo người nâng chân |
| `russian-twist` | CORE | Russian twist | Ngồi xoay người |
| `deadlift` | FULL_BODY | Deadlift | Kéo tạ từ sàn |
| `kettlebell-swing` | FULL_BODY | Kettlebell swing | Vung tạ ấm |

## Files and owners

| Worker | Files |
|---|---|
| Core | `crates/contracts/**`, `crates/domain/**`, `crates/mobile-core/**`, and running `pnpm types`, which writes `apps/mobile/src/lib/ipc/bindings.ts` |
| Android | `plugins/android-platform/**`, `apps/mobile/src-tauri/**` |
| Screens | `apps/mobile/src/**` except `bindings.ts` |
| Afterwards | `docs/**`, `README.md`, `specs/*/validation.md` |

The first step is short and comes before the others: the Core worker adds the migration, the types, the commands and `bindings.ts` exactly as above. Then all three can work at once. In the shell: `fitness_commands.rs` (new), `build.rs`, `capabilities/main.json`, `lib.rs`, `bridge.rs`, `jni.rs`, `android.rs`, `watch.rs`. Screens go to `features/{activity,gym,plan,progress}/`: reminders to `plan`, goals to `progress`.

## Acceptance for the phase

In airplane mode on one phone (M3, E7, E8), in this order: make a routine with two exercises; plan it for today with a reminder; receive the reminder; start the workout from the plan; save three sets; stop the app by force; open it and find the sets and the running time; finish; see the plan as done, the workout in the week, the goal raised and the record of the exercise.

Each specification has its own scenarios. Results go to `specs/<feature>/validation.md`. An emulator result is not proof for a phone.

## Only the owner can do

- Answer the [first question](#first-question-for-the-owner) (D9).
- Try reminders, the rest signal with the screen off, and the battery settings on the OPPO phone. Emulators cannot show what its battery manager does.
- Check the Vietnamese exercise names with people who train.
- Provide a Firebase project if remote notifications are wanted.

## Known limits

- Without export or backup, losing the phone, removing the app or clearing its storage loses all records.
- Reminders can be about 10 minutes late, or later while the phone saves battery. The rest signal can be late, or not come at all, when another app is open.
- After a restart, the time of a running timer depends on the clock of the phone, and the app says so.
- One reminder for each workout, none for habits. Kilograms only. No supersets, timed exercises, pictures or instructions.
- A workout is not matched with a plan by itself, including GPS runs and imports.
