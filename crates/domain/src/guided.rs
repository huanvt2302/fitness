//! Guided workouts and quick logs. Only what the person did counts. A plan or a timer completes nothing.

use crate::{NewActivity, ValidationError, activity::check_entry};

/// Longer ones are almost always a wrong time.
pub const MAX_QUICK_LOG_MS: i64 = 12 * 60 * 60 * 1000;

/// All planned sets were done. Without a plan, one is enough.
#[must_use]
pub fn is_complete(done: usize, target_sets: Option<u32>) -> bool {
    done >= target_sets.map_or(1, |target| target.max(1) as usize)
}

/// The next exercise after this one that is not completed, from the start again after the last one.
#[must_use]
pub fn next_open(current: usize, completed: &[bool]) -> Option<usize> {
    let count = completed.len();
    (1..=count).map(|step| (current + step) % count).find(|place| !completed[*place])
}

/// A quick log has no pauses, and is written down after the workout.
pub fn check_quick_log(data: &NewActivity, now_ms: i64) -> Result<(), ValidationError> {
    let refused = |reason| Err(ValidationError { field: "endedAt", reason });
    if data.ended_at_ms.saturating_sub(data.started_at_ms) < 60_000 {
        return refused("tooShort");
    }
    if data.ended_at_ms.saturating_sub(data.started_at_ms) > MAX_QUICK_LOG_MS {
        return refused("overHalfDay");
    }
    check_entry(data, now_ms)?;
    if data.ended_at_ms > now_ms.saturating_add(5 * 60_000) { refused("inFuture") } else { Ok(()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ActivityType, DataSource};

    #[test]
    fn an_exercise_is_completed_by_its_planned_sets_only() {
        assert_eq!([0, 2, 3, 4].map(|done| is_complete(done, Some(3))), [false, false, true, true]);
        assert_eq!([0, 1].map(|done| is_complete(done, None)), [false, true]);
    }

    #[test]
    fn the_next_exercise_can_be_one_that_was_passed_over() {
        assert_eq!(next_open(0, &[true, false, false]), Some(1));
        assert_eq!(next_open(2, &[false, true, true]), Some(0));
        assert_eq!(next_open(1, &[true, false]), Some(1));
        assert_eq!(next_open(1, &[true, true]), None);
        assert_eq!(next_open(0, &[]), None);
    }

    #[test]
    fn a_quick_log_is_in_the_past_and_not_longer_than_half_a_day() {
        let now = 1_800_000_000_000;
        let check = |start: i64, end: i64| {
            let data = NewActivity {
                activity_type: ActivityType::Gym,
                source: DataSource::Manual,
                title: None,
                started_at_ms: now + start * 60_000,
                ended_at_ms: now + end * 60_000,
                utc_offset_minutes: 420,
                active_ms: (end - start) * 60_000,
                distance_m: None,
                avg_heart_rate_bpm: None,
                notes: None,
            };
            check_quick_log(&data, now).map_err(|error| (error.field, error.reason))
        };
        assert_eq!(check(-60, 0), Ok(()));
        assert_eq!(check(-720, 0), Ok(()));
        assert_eq!(check(-721, 0), Err(("endedAt", "overHalfDay")));
        assert_eq!(check(-60, -60), Err(("endedAt", "tooShort")));
        assert_eq!(check(-60, -61), Err(("endedAt", "tooShort")));
        assert_eq!(check(-60, 6), Err(("endedAt", "inFuture")));
        assert_eq!(check(6, 60), Err(("startedAt", "inFuture")));
    }
}
