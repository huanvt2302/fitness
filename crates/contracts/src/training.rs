//! Year recap and training details (F21). These values never leave the phone.
//! Dates are `YYYY-MM-DD`, local. Weeks begin on Monday. `null` means not available, which differs from zero.

use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use crate::{ActivityRecord, Exercise, MuscleGroup, TypeTotals};

requests! {
    // `year: null` asks for the newest year with a workout.
    RecapRequest { year: Option<i32> }
}

answers! {
    // `years`: all with a workout, newest first. `recap` is null only when there is none.
    Recap { years: Vec<i32>, recap: Option<YearRecap> }
    // `busiest_month` is null when only one month has workouts. `types`: longest time first.
    YearRecap {
        year: i32,
        // The year has not ended.
        so_far: bool,
        workouts: u32,
        active_ms: i64,
        active_days: u32,
        best_weeks_in_a_row: u32,
        months: Vec<RecapMonth>,
        busiest_month: Option<u32>,
        types: Vec<TypeTotals>,
        without_distance: u32,
        records: Vec<ActivityRecord>,
        gym: Option<RecapGym>,
    }
    // 1 is January.
    RecapMonth { month: u32, workouts: u32, active_ms: i64 }
    // `lifted_g`: weight times repetitions, null when no set has a weight. At most 3 exercises, most sets first.
    RecapGym {
        sets: u32,
        sets_without_weight: u32,
        lifted_g: Option<i64>,
        exercises: Vec<ExerciseSets>,
    }
    ExerciseSets { exercise: Exercise, sets: u32 }

    // `muscles`: every group, for this week and the 3 before. `gym_weeks`: 12, oldest first. Both are empty
    // without a set. `run_weeks`: only those with a run that counts, of the last 12, newest first.
    // `best_runs`: by distance. One that was never run is missing.
    Training {
        muscles: Vec<MuscleSets>,
        gym_weeks: Vec<GymWeek>,
        run_weeks: Vec<RunWeek>,
        best_runs: Vec<BestRun>,
    }
    MuscleSets { muscle_group: MuscleGroup, sets: u32 }
    // `lifted_g` is 0 without a set, and null when no set of the week has a weight.
    GymWeek { week_start: String, sets: u32, sets_without_weight: u32, lifted_g: Option<i64> }
    RunWeek { week_start: String, runs: u32, distance_m: f64, pace_s_per_km: u32 }
    BestRun { kilometres: u32, active_ms: i64, session_id: Uuid, date: String }
}
