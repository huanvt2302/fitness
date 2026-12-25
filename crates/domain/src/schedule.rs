//! Calculates when a recurring workout happens, in the user's local time.

use chrono::{DateTime, Datelike, Days, LocalResult, NaiveDate, NaiveTime, TimeDelta, TimeZone, Utc};
use chrono_tz::Tz;

#[derive(Debug, Clone, PartialEq)]
pub struct Schedule {
    pub start_date: NaiveDate,
    pub end_date: Option<NaiveDate>,
    pub local_time: NaiveTime,
    /// Bit 0 is Monday. Zero means the workout happens once, on `start_date`.
    pub weekday_mask: u8,
    pub is_rest_day: bool,
    pub reminder_minutes_before: Option<u32>,
    pub exceptions: Vec<Exception>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Exception {
    pub original_date: NaiveDate,
    pub action: ExceptionAction,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ExceptionAction {
    Skip,
    Move { date: NaiveDate, time: Option<NaiveTime> },
}

/// May cross midnight, for example 22:00 to 07:00.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct QuietHours {
    pub from: NaiveTime,
    pub until: NaiveTime,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reminder {
    /// Identifies the occurrence, even after it is moved.
    pub original_date: NaiveDate,
    pub fire_at: DateTime<Utc>,
}

impl Schedule {
    fn occurs_on(&self, date: NaiveDate) -> bool {
        if date < self.start_date || self.end_date.is_some_and(|end| date > end) {
            return false;
        }
        if self.weekday_mask == 0 {
            return date == self.start_date;
        }
        self.weekday_mask & (1 << date.weekday().num_days_from_monday()) != 0
    }

    /// Reminders after `now` and up to `days` ahead, in order.
    #[must_use]
    pub fn reminders(
        &self,
        zone: Tz,
        now: DateTime<Utc>,
        days: u64,
        quiet: Option<QuietHours>,
    ) -> Vec<Reminder> {
        let Some(before) = self.reminder_minutes_before.filter(|_| !self.is_rest_day) else {
            return Vec::new();
        };
        let today = now.with_timezone(&zone).date_naive();
        let horizon = now + TimeDelta::days(i64::try_from(days).unwrap_or(i64::MAX / 100_000_000));
        let mut dates: Vec<NaiveDate> = (0..=days + 1)
            .filter_map(|n| today.checked_add_days(Days::new(n)))
            .filter(|d| self.occurs_on(*d))
            .collect();
        // A moved occurrence can come from a date outside the window.
        for exception in &self.exceptions {
            if self.occurs_on(exception.original_date) && !dates.contains(&exception.original_date) {
                dates.push(exception.original_date);
            }
        }
        let mut result: Vec<Reminder> = dates
            .into_iter()
            .filter_map(|original| {
                let exception = self.exceptions.iter().find(|e| e.original_date == original);
                let (date, time) = match exception.map(|e| &e.action) {
                    Some(ExceptionAction::Skip) => return None,
                    Some(ExceptionAction::Move { date, time }) => (*date, time.unwrap_or(self.local_time)),
                    None => (original, self.local_time),
                };
                let fire_at = resolve(zone, date, time)? - TimeDelta::minutes(i64::from(before));
                let fire_at = quiet.map_or(Some(fire_at), |q| q.delay(zone, fire_at))?;
                (fire_at > now && fire_at <= horizon).then_some(Reminder { original_date: original, fire_at })
            })
            .collect();
        result.sort_by_key(|r| r.fire_at);
        result
    }
}

impl QuietHours {
    /// Moves a reminder inside quiet hours to their end.
    fn delay(self, zone: Tz, at: DateTime<Utc>) -> Option<DateTime<Utc>> {
        let local = at.with_timezone(&zone);
        let time = local.time();
        let crosses_midnight = self.from > self.until;
        let quiet = if crosses_midnight {
            time >= self.from || time < self.until
        } else {
            time >= self.from && time < self.until
        };
        if !quiet {
            return Some(at);
        }
        let date = if crosses_midnight && time >= self.from {
            local.date_naive().succ_opt()?
        } else {
            local.date_naive()
        };
        resolve(zone, date, self.until)
    }
}

/// A time skipped by daylight saving moves forward. A repeated time uses the first one.
fn resolve(zone: Tz, date: NaiveDate, time: NaiveTime) -> Option<DateTime<Utc>> {
    let mut local = date.and_time(time);
    for _ in 0..=8 {
        match zone.from_local_datetime(&local) {
            LocalResult::Single(t) | LocalResult::Ambiguous(t, _) => return Some(t.with_timezone(&Utc)),
            LocalResult::None => local += TimeDelta::minutes(15),
        }
    }
    None
}
