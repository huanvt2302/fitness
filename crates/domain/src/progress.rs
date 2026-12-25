//! Weeks, months and rows of weeks. Weeks begin on Monday.

use std::collections::BTreeSet;

use jiff::{ToSpan, civil::Date};

#[must_use]
pub fn week_start(date: Date) -> Date {
    let days = i64::from(date.weekday().to_monday_zero_offset());
    date.checked_sub(days.days()).unwrap_or(date)
}

fn weeks_before(date: Date, weeks: i64) -> Date {
    date.checked_sub(weeks.weeks()).unwrap_or(Date::MIN)
}

/// First and last day of the last `count` weeks, oldest first. The last one holds `today`.
#[must_use]
pub fn weeks(today: Date, count: u32) -> Vec<(Date, Date)> {
    let this = week_start(today);
    let start = |back: u32| weeks_before(this, i64::from(back));
    (0..count).rev().map(|back| (start(back), start(back).saturating_add(6.days()))).collect()
}

/// First and last day of the last `count` months, oldest first.
#[must_use]
pub fn months(today: Date, count: u32) -> Vec<(Date, Date)> {
    let this = today.first_of_month();
    let start = |back: u32| this.checked_sub(i64::from(back).months()).unwrap_or(Date::MIN);
    (0..count).rev().map(|back| (start(back), start(back).last_of_month())).collect()
}

/// Weeks in a row with a workout: up to now, and the longest row ever. An empty current week ends nothing.
#[must_use]
pub fn weeks_in_a_row(dates: impl IntoIterator<Item = Date>, today: Date) -> (u32, u32) {
    let weeks: BTreeSet<Date> = dates.into_iter().map(week_start).collect();
    let (mut best, mut row, mut last) = (0, 0, None);
    for week in &weeks {
        row = if last == Some(weeks_before(*week, 1)) { row + 1 } else { 1 };
        best = best.max(row);
        last = Some(*week);
    }
    let this = week_start(today);
    let mut week = if weeks.contains(&this) { this } else { weeks_before(this, 1) };
    let mut now = 0;
    while weeks.contains(&week) {
        now += 1;
        week = weeks_before(week, 1);
    }
    (now, best)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(text: &str) -> Date {
        text.parse().unwrap()
    }

    #[test]
    fn a_week_is_monday_to_sunday_also_across_years() {
        assert_eq!(week_start(d("2027-01-03")), d("2026-12-28"));
        assert_eq!(week_start(d("2027-01-04")), d("2027-01-04"));
        let weeks = weeks(d("2027-01-04"), 2);
        assert_eq!(weeks, [(d("2026-12-28"), d("2027-01-03")), (d("2027-01-04"), d("2027-01-10"))]);
    }

    #[test]
    fn months_have_their_own_length() {
        let months = months(d("2028-03-31"), 2);
        assert_eq!(months, [(d("2028-02-01"), d("2028-02-29")), (d("2028-03-01"), d("2028-03-31"))]);
    }

    #[test]
    fn an_empty_current_week_does_not_end_the_row() {
        let days = ["2026-11-02", "2026-11-09", "2026-11-16", "2026-12-14", "2026-12-20", "2026-12-21"];
        let row = |today| weeks_in_a_row(days.map(d), d(today));
        assert_eq!(row("2026-12-27"), (2, 3));
        assert_eq!(row("2027-01-03"), (2, 3));
        assert_eq!(row("2027-01-04"), (0, 3));
        assert_eq!(weeks_in_a_row([], d("2027-01-04")), (0, 0));
    }
}
