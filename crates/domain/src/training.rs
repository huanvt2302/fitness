//! Rules of the year recap and the training details.

use std::ops::RangeInclusive;

use jiff::civil::Date;

/// The months that a recap shows. Those before the very first workout and those to come are left out, not zero.
/// `first` is the month of the very first workout when that was in this year; `last` is the last one with a workout.
#[must_use]
pub fn months_of(year: i16, first: Option<i8>, last: i8, today: Date) -> RangeInclusive<i8> {
    let end = match year.cmp(&today.year()) {
        std::cmp::Ordering::Less => 12,
        std::cmp::Ordering::Equal => last.max(today.month()),
        std::cmp::Ordering::Greater => last,
    };
    first.unwrap_or(1)..=end
}

/// The place of the month with most workouts, then most time, then the earliest. `None` when there is no other one.
#[must_use]
pub fn busiest(months: &[(u32, i64)]) -> Option<usize> {
    if months.iter().filter(|month| month.0 > 0).count() < 2 {
        return None;
    }
    // The first of equal ones: `max_by_key` alone would take the last.
    (0..months.len()).rev().max_by_key(|place| months[*place])
}

/// A kilometre of a recorded run. The last one of a run is usually shorter.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Split {
    pub position: i64,
    pub distance_m: f64,
    pub active_ms: i64,
    pub has_gap: bool,
}

/// The shortest time for `kilometres` whole ones in a row, without a gap in the signal. The splits are in order.
#[must_use]
pub fn best_ms(splits: &[Split], kilometres: usize) -> Option<i64> {
    let is_whole = |split: &Split| split.distance_m >= 999.99 && !split.has_gap;
    splits
        .windows(kilometres.max(1))
        .filter(|row| row.iter().all(is_whole))
        .filter(|row| row.windows(2).all(|pair| pair[1].position == pair[0].position + 1))
        .map(|row| row.iter().map(|split| split.active_ms).sum())
        .min()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_recap_shows_only_months_that_could_have_a_workout() {
        let today: Date = "2026-06-10".parse().unwrap();
        assert_eq!(months_of(2025, None, 3, today), 1..=12);
        assert_eq!(months_of(2025, Some(9), 9, today), 9..=12);
        assert_eq!(months_of(2026, None, 2, today), 1..=6);
        // A workout can be dated after today when the time zone has changed.
        assert_eq!(months_of(2026, Some(7), 7, today), 7..=7);
        assert_eq!(months_of(2027, None, 1, today), 1..=1);
    }

    #[test]
    fn the_busiest_month_needs_another_one_and_ties_have_an_order() {
        assert_eq!(busiest(&[]), None);
        assert_eq!(busiest(&[(0, 0), (5, 9)]), None);
        assert_eq!(busiest(&[(2, 90), (3, 10), (0, 0)]), Some(1));
        assert_eq!(busiest(&[(3, 10), (3, 11)]), Some(1));
        assert_eq!(busiest(&[(1, 1), (3, 11), (3, 11)]), Some(1));
    }

    fn splits(minutes: &[i64]) -> Vec<Split> {
        let split = |(place, minutes): (usize, &i64)| Split {
            position: place as i64 + 1,
            distance_m: 1000.0,
            active_ms: minutes * 60_000,
            has_gap: false,
        };
        minutes.iter().enumerate().map(split).collect()
    }

    #[test]
    fn the_best_time_is_made_of_whole_kilometres_that_follow_each_other() {
        let mut run = splits(&[7, 5, 5, 4, 5, 5, 1]);
        run[6].distance_m = 400.0;
        assert_eq!(best_ms(&run, 1), Some(240_000));
        assert_eq!(best_ms(&run, 5), Some(24 * 60_000));
        assert_eq!(best_ms(&run, 10), None);
        run[2].has_gap = true;
        assert_eq!((best_ms(&run, 1), best_ms(&run, 5)), (Some(240_000), None));
        let mut run = splits(&[5, 5, 5]);
        run[2].position = 4;
        assert_eq!((best_ms(&run, 2), best_ms(&run, 3)), (Some(600_000), None));
        assert_eq!(best_ms(&[], 1), None);
    }
}
