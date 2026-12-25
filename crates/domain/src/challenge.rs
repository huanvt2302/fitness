//! Rules for group challenges (F19). The phone and the API both call these.

use jiff::{Timestamp, ToSpan, civil::Date, tz::TimeZone};

use crate::ValidationError;

/// Both ends count.
pub const MAX_DAYS: i32 = 92;
const MAX_DAYS_AHEAD: i32 = 60;
/// Numbers can still be shared so many days after the last day.
const OPEN_DAYS_AFTER: i32 = 3;

type Checked<T> = Result<T, ValidationError>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChallengeKind {
    /// Their number.
    Workouts,
    /// Whole minutes.
    ActiveMinutes,
    /// Whole metres of running.
    RunDistance,
}

impl ChallengeKind {
    pub fn check_target(self, target: u32) -> Checked<()> {
        let allowed = match self {
            Self::Workouts => 1..=200,
            Self::ActiveMinutes => 10..=20_000,
            Self::RunDistance => 1_000..=2_000_000,
        };
        if allowed.contains(&target) { Ok(()) } else { Err(ValidationError::new("target", "outOfRange")) }
    }

    pub fn check_value(self, value: u32) -> Checked<()> {
        let most = match self {
            Self::Workouts => 1_000,
            Self::ActiveMinutes => 150_000,
            Self::RunDistance => 10_000_000,
        };
        if value <= most { Ok(()) } else { Err(ValidationError::new("value", "outOfRange")) }
    }
}

fn days(from: Date, to: Date) -> i32 {
    from.duration_until(to).as_hours().try_into().map_or(i32::MAX, |hours: i32| hours / 24)
}

/// `slack_days` is 0 on the phone. The server uses 1, because it does not know the zone of the phone.
pub fn check_dates(start: Date, end: Date, today: Date, slack_days: i32) -> Checked<()> {
    if !(-slack_days..=MAX_DAYS_AHEAD + slack_days).contains(&days(today, start)) {
        return Err(ValidationError::new("startDate", "outOfRange"));
    }
    if !(0..MAX_DAYS).contains(&days(start, end)) {
        return Err(ValidationError::new("endDate", "outOfRange"));
    }
    Ok(())
}

/// Whether numbers can be shared on this day of the phone.
#[must_use]
pub fn is_open_on(start: Date, end: Date, today: Date) -> bool {
    start <= today && days(end, today) <= OPEN_DAYS_AFTER
}

/// Whether it is an open day anywhere on earth.
#[must_use]
pub fn may_be_open_at(start: Date, end: Date, now: Timestamp) -> bool {
    let begins = |date: Date| TimeZone::UTC.to_timestamp(date.at(0, 0, 0, 0)).ok();
    let from = begins(start).and_then(|at| at.checked_sub(14.hours()).ok());
    let until = begins(end).and_then(|at| at.checked_add((4 * 24 + 12).hours()).ok());
    from.is_some_and(|from| from <= now) && until.is_some_and(|until| now < until)
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    const START: Date = date(2026, 12, 28);

    #[test]
    fn numbers_stay_within_their_range() {
        use ChallengeKind::{ActiveMinutes, RunDistance, Workouts};
        for (kind, low, high, most) in [
            (Workouts, 1, 200, 1_000),
            (ActiveMinutes, 10, 20_000, 150_000),
            (RunDistance, 1_000, 2_000_000, 10_000_000),
        ] {
            assert!(kind.check_target(low).is_ok() && kind.check_target(high).is_ok());
            assert!(kind.check_target(low - 1).is_err() && kind.check_target(high + 1).is_err());
            assert!(kind.check_value(0).is_ok() && kind.check_value(most).is_ok());
            assert!(kind.check_value(most + 1).is_err());
        }
    }

    #[test]
    fn dates_stay_within_their_range() {
        let check = |start: i64, end: i64, slack| {
            let day = |days: i64| START.checked_add(days.days()).unwrap();
            check_dates(day(start), day(end), START, slack).map_err(|error| error.field)
        };
        assert_eq!(check(0, 0, 0), Ok(()));
        assert_eq!(check(60, 151, 0), Ok(()));
        assert_eq!(check(60, 152, 0), Err("endDate"));
        assert_eq!(check(1, 0, 0), Err("endDate"));
        assert_eq!([check(-1, 5, 0), check(61, 62, 0)], [Err("startDate"); 2]);
        assert_eq!([check(-1, 5, 1), check(61, 62, 1)], [Ok(()); 2]);
        assert_eq!([check(-2, 5, 1), check(62, 62, 1)], [Err("startDate"); 2]);
    }

    /// The server may never refuse on a day on which some phone offers to share.
    #[test]
    fn the_server_accepts_every_open_day_of_every_zone() {
        let end = date(2026, 12, 31);
        // The offsets in use.
        for hours in -12..=14 {
            let zone = TimeZone::fixed(jiff::tz::offset(hours));
            for quarter in -200..=800 {
                let now = zone.to_timestamp(START.at(0, 0, 0, 0)).unwrap();
                let now = now.checked_add((quarter * 15).minutes()).unwrap();
                if is_open_on(START, end, zone.to_datetime(now).date()) {
                    assert!(may_be_open_at(START, end, now), "{hours} {now}");
                }
            }
        }
        assert!(!is_open_on(START, end, date(2026, 12, 27)) && !is_open_on(START, end, date(2027, 1, 4)));
        assert!(is_open_on(START, end, date(2027, 1, 3)));
        for far in ["2026-12-27T09:59:59Z", "2027-01-04T12:00:00Z"] {
            assert!(!may_be_open_at(START, end, far.parse().unwrap()), "{far}");
        }
    }
}
