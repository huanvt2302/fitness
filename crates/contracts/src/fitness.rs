//! Personal fitness (Phase 2). These values never leave the phone.
//! Dates are `YYYY-MM-DD` and times `HH:MM`, both local. Weeks begin on Monday.

use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use crate::{ActivityDto, ActivityKind, DayKind, ProgramKey, RunState, SourceKind};

names! {
    // What may be changed: everything; all but type and distance; title and notes; notes; all in the quick log.
    EditScope { All, Gym, Words, Notes, QuickLog }
    // A gym workout with neither is a detailed one.
    SessionType { GuidedWorkout, QuickLog }
    MuscleGroup { Chest, Back, Legs, Shoulders, Arms, Core, FullBody }
    OccurrenceStatus { Planned, InProgress, Done, Skipped, Rest, Past }
    OccurrenceAction { Skip, Move, Done, Restore }
    PhonePage { Notifications, App, Location, Policy }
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
    // `occurrence`: the planned workout. Without it, the one of today.
    GymSuggestRequest { occurrence: Option<OccurrenceRef> }
    // `exercises` replace those of the routine, for this workout only. `title` is for a workout without a routine and
    // without a plan.
    GymStartRequest {
        routine_id: Option<Uuid>,
        occurrence: Option<OccurrenceRef>,
        utc_offset_minutes: i32,
        exercises: Option<Vec<RoutineExercise>>,
        title: Option<String>,
        session_type: Option<SessionType>,
    }
    // `number`: which set of the exercise, from 1. Sent again, it adds nothing.
    GuidedSetRequest { session_id: Uuid, workout_exercise_id: Uuid, number: u32 }
    GuidedShowRequest { session_id: Uuid, workout_exercise_id: Uuid }
    // `id` is null for a new one. The photo stays unless a draft replaces it or it is removed.
    QuickLogRequest {
        id: Option<Uuid>,
        started_at_ms: i64,
        ended_at_ms: i64,
        utc_offset_minutes: i32,
        muscles: Vec<MuscleGroup>,
        notes: Option<String>,
        photo_draft_id: Option<Uuid>,
        remove_photo: bool,
        occurrence: Option<OccurrenceRef>,
    }
    GymExerciseAddRequest { session_id: Uuid, exercises: Vec<RoutineExercise> }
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
        quick_log: Option<QuickLog>,
    }
    // No muscles: not told. The photo is on this phone only.
    QuickLog { muscles: Vec<MuscleGroup>, photo: Option<WorkoutPhoto> }
    WorkoutPhoto { id: Uuid, width: u32, height: u32 }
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
    // Without repetitions: done, and nobody said how many.
    GymSet { id: Uuid, reps: Option<u32>, weight_g: Option<i64>, completed_at_ms: i64 }
    WorkoutExercise {
        id: Uuid,
        exercise: Exercise,
        target_sets: Option<u32>,
        target_reps: Option<u32>,
        rest_seconds: Option<u32>,
        sets: Vec<GymSet>,
        // All planned sets were done.
        is_complete: bool,
        suggested_reps: Option<u32>,
        suggested_weight_g: Option<i64>,
    }
    GymWorkout {
        session_id: Uuid,
        is_open: bool,
        session_type: Option<SessionType>,
        // The one on the screen of an open guided workout.
        current_exercise_id: Option<Uuid>,
        exercises: Vec<WorkoutExercise>,
        rest_ends_at_ms: Option<i64>,
    }
    // `weight_g`: from the coach or from the last time.
    ReadyExercise {
        exercise: Exercise,
        target_sets: Option<u32>,
        target_reps: Option<u32>,
        rest_seconds: Option<u32>,
        weight_g: Option<i64>,
    }
    // A workout that can start at once. It has a `routine_id` with its `name`, or a `kind`.
    ReadyWorkout {
        routine_id: Option<Uuid>,
        name: Option<String>,
        kind: Option<DayKind>,
        exercises: Vec<ReadyExercise>,
    }
    // The best one first. `title` belongs to the planned workout, `program` to those with a `kind`.
    GymSuggestion {
        occurrence: Option<OccurrenceRef>,
        title: Option<String>,
        program: Option<ProgramKey>,
        workouts: Vec<ReadyWorkout>,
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
