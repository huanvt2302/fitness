//! Milestones of the journey (F16). They are calculated each time, so a changed record can never leave a wrong one.

use jiff::{ToSpan, civil::Date};

use crate::progress::week_start;

/// A finished workout. A list of them is in the order in which they happened.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Workout {
    pub date: Date,
    /// Metres, for a run with a known distance.
    pub run_m: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MilestoneKind {
    FirstWorkout,
    WorkoutsTotal,
    RunDistance,
    RunDistanceTotal,
    WeeksInARow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Milestone {
    pub kind: MilestoneKind,
    /// Workouts, metres or weeks.
    pub value: i64,
    /// The place in the list of the workout that reached it.
    pub workout: usize,
}

const RUNS_M: [i64; 4] = [5_000, 10_000, 21_097, 42_195];
const RUN_TOTALS_M: [i64; 5] = [50_000, 100_000, 250_000, 500_000, 1_000_000];
const WEEKS: [i64; 5] = [4, 8, 12, 26, 52];

/// In the order in which they were reached.
#[must_use]
pub fn milestones(workouts: &[Workout]) -> Vec<Milestone> {
    let mut found = Vec::new();
    let mut runs = RUNS_M.as_slice();
    let mut weeks = WEEKS.as_slice();
    let (mut total_m, mut next_total) = (0.0, 0);
    let (mut row, mut last_week): (i64, Option<Date>) = (0, None);
    for (place, workout) in workouts.iter().enumerate() {
        let mut reach = |kind, value| found.push(Milestone { kind, value, workout: place });
        let count = i64::try_from(place).unwrap_or(i64::MAX - 1) + 1;
        if count == 1 {
            reach(MilestoneKind::FirstWorkout, 1);
        } else if matches!(count, 10 | 25 | 50) || count % 100 == 0 {
            reach(MilestoneKind::WorkoutsTotal, count);
        }
        if let Some(distance) = workout.run_m {
            // One run can pass several. Only the longest is worth a line.
            let passed = runs.iter().take_while(|step| distance >= as_metres(**step)).count();
            if let Some(longest) = runs[..passed].last() {
                reach(MilestoneKind::RunDistance, *longest);
            }
            runs = &runs[passed..];
            total_m += distance;
            while total_m >= as_metres(total_step(next_total)) {
                reach(MilestoneKind::RunDistanceTotal, total_step(next_total));
                next_total += 1;
            }
        }
        let week = week_start(workout.date);
        if last_week != Some(week) {
            let follows = last_week.is_some_and(|last| last.saturating_add(1.week()) == week);
            row = if follows { row + 1 } else { 1 };
            last_week = Some(week);
            if let Some((next, later)) = weeks.split_first().filter(|(next, _)| row == **next) {
                reach(MilestoneKind::WeeksInARow, *next);
                weeks = later;
            }
        }
    }
    found
}

/// The listed totals, then every 1,000 km.
fn total_step(number: usize) -> i64 {
    RUN_TOTALS_M.get(number).copied().unwrap_or_else(|| {
        let more = i64::try_from(number - RUN_TOTALS_M.len()).unwrap_or(i64::MAX / 2_000_000);
        (more + 2) * 1_000_000
    })
}

#[expect(clippy::cast_precision_loss, reason = "the steps are far below 2^52")]
fn as_metres(step: i64) -> f64 {
    step as f64
}

#[cfg(test)]
mod tests {
    use super::{MilestoneKind::*, *};

    fn day(number: i64) -> Date {
        // A Monday.
        jiff::civil::date(2026, 1, 5).checked_add(number.days()).unwrap()
    }

    fn list(workouts: &[Workout]) -> Vec<(MilestoneKind, i64, usize)> {
        milestones(workouts).iter().map(|m| (m.kind, m.value, m.workout)).collect()
    }

    #[test]
    fn numbers_of_workouts() {
        assert_eq!(list(&[]), []);
        let same_day = vec![Workout { date: day(0), run_m: None }; 300];
        let expected = [(1, 0), (10, 9), (25, 24), (50, 49), (100, 99), (200, 199), (300, 299)];
        let kind = |value| if value == 1 { FirstWorkout } else { WorkoutsTotal };
        assert_eq!(list(&same_day), expected.map(|(value, place)| (kind(value), value, place)));
    }

    #[test]
    fn one_run_reaches_only_its_longest_distance() {
        let run = |distance| Workout { date: day(0), run_m: Some(distance) };
        let runs = [run(4_999.9), run(10_000.0), run(5_000.0), run(21_096.0), run(21_097.0), run(99_000.0)];
        let found = list(&runs);
        let single: Vec<_> = found.iter().filter(|m| m.0 == RunDistance).copied().collect();
        assert_eq!(single, [(RunDistance, 10_000, 1), (RunDistance, 21_097, 4), (RunDistance, 42_195, 5)]);
        let totals: Vec<_> = found.iter().filter(|m| m.0 == RunDistanceTotal).copied().collect();
        assert_eq!(totals, [(RunDistanceTotal, 50_000, 4), (RunDistanceTotal, 100_000, 5)]);
    }

    #[test]
    fn totals_go_on_every_thousand_kilometres() {
        let runs = vec![Workout { date: day(0), run_m: Some(100_000.0) }; 31];
        let totals: Vec<_> =
            list(&runs).into_iter().filter(|m| m.0 == RunDistanceTotal).map(|m| (m.1 / 1000, m.2)).collect();
        let expected = [(50, 0), (100, 0), (250, 2), (500, 4), (1000, 9), (2000, 19), (3000, 29)];
        assert_eq!(totals, expected);
    }

    #[test]
    fn weeks_count_only_the_first_time() {
        // Four weeks, a gap, then nine weeks, with two workouts in some of them.
        let weeks = [0, 1, 2, 3].into_iter().chain(5..14);
        let workouts: Vec<_> = weeks
            .flat_map(|week| [week * 7, week * 7 + 6])
            .map(|number| Workout { date: day(number), run_m: None })
            .collect();
        let rows: Vec<_> = list(&workouts).into_iter().filter(|m| m.0 == WeeksInARow).collect();
        assert_eq!(rows, [(WeeksInARow, 4, 6), (WeeksInARow, 8, 22)]);
    }
}
