//! The content of the saved file. Later versions may only add fields, with `#[serde(default)]`.

use fitness_contracts::{
    ActivityKind, CoachProfile, CoachReview, DataCounts, GoalKind, MuscleGroup, OccurrenceRef,
    PersonalProfile, PersonalStep, SessionType, SourceKind,
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

macro_rules! rows {
    ($($name:ident { $($(#[$note:meta])* $field:ident: $ty:ty),+ $(,)? })+) => { $(
        #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
        #[serde(rename_all = "camelCase", deny_unknown_fields)]
        pub struct $name { $($(#[$note])* pub $field: $ty),+ }
    )+ };
}

rows! {
    // manifest.json
    Manifest {
        format: String,          // "fitnesscircle-export"
        format_version: u32,     // 1 or 2, see `Archive::version`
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
        // Since 0.8. Missing when the coach was never used, so that an older app can read the file.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        coach: Option<CoachRow>,
        // Since 0.9.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        personal: Option<PersonalRow>,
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
        // The next three since 0.14. The last two only for QUICK_LOG.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        session_type: Option<SessionType>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        muscles: Vec<MuscleGroup>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        photo: Option<PhotoRow>,
    }
    // The picture is in fitness/photos/<id>.jpg.
    PhotoRow { id: Uuid, width: i32, height: i32 }
    WorkoutRow {
        id: Uuid,
        exercise_id: Uuid,
        target_sets: Option<u32>,
        target_reps: Option<u32>,
        rest_seconds: Option<u32>,
        sets: Vec<SetRow>,
    }
    SetRow {
        id: Uuid,
        // Since 0.14 it can be missing: nobody said how many.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reps: Option<u32>,
        weight_g: Option<i64>,
        completed_at_ms: i64,
    }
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
    // The profile has no age.
    PersonalRow {
        birth_year: Option<i32>,
        profile: PersonalProfile,
        step: Option<PersonalStep>,
        is_finished: bool,
    }
    // `profile`: only in files of 0.8. Later it is in `personal`.
    CoachRow { profile: Option<CoachProfile>, plan: Option<CoachPlanRow>, workouts: Vec<CoachWorkoutRow> }
    CoachPlanRow {
        summary: String,
        progression: String,
        start_date: String,
        end_date: String,
        local_time: String,
        created_at_ms: i64,
        days: Vec<CoachDayRow>,
    }
    CoachDayRow { routine_id: Uuid, weekday: u8, focus: String, weights: Vec<CoachWeightRow> }
    // For the next workout of that day.
    CoachWeightRow { exercise_id: Uuid, weight_g: i64 }
    CoachWorkoutRow {
        session_id: Uuid,
        routine_id: Option<Uuid>,
        review: Option<CoachReview>,
        reviewed_at_ms: Option<i64>,
        applied_at_ms: Option<i64>,
    }
    RemindersRow { enabled: bool, quiet_from: Option<String>, quiet_until: Option<String> }
}

pub const FORMAT: &str = "fitnesscircle-export";
/// The newest that this app can read.
pub const VERSION: u32 = 2;

impl Archive {
    /// An app before 0.14 can read a file without anything new, and must say of others that it is too old.
    pub fn version(&self) -> u32 {
        let is_new = |a: &ActivityRow| {
            let mut sets = a.gym.iter().flat_map(|w| &w.sets);
            a.session_type.is_some()
                || !a.muscles.is_empty()
                || a.photo.is_some()
                || sets.any(|s| s.reps.is_none())
        };
        if self.activities.iter().any(is_new) { 2 } else { 1 }
    }

    pub fn counts(&self) -> DataCounts {
        let gym = self.activities.iter().flat_map(|a| &a.gym);
        DataCounts {
            activities: count(self.activities.len()),
            routes: count(self.activities.iter().filter(|a| a.has_route()).count()),
            sets: count(gym.map(|w| w.sets.len()).sum()),
            routines: count(self.routines.len()),
            exercises: count(self.exercises.len()),
            plans: count(self.plans.len()),
            goals: count(self.goals.len()),
            habits: count(self.habits.len()),
            step_days: count(self.steps.len()),
        }
    }
}

impl ActivityRow {
    pub fn has_route(&self) -> bool {
        self.run.as_ref().is_some_and(|run| run.points > 0)
    }
}

pub fn count(number: usize) -> u32 {
    u32::try_from(number).unwrap_or(u32::MAX)
}
