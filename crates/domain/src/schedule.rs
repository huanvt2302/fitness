//! Calculates when a recurring workout happens, in the user's local time.

use std::collections::BTreeSet;

use jiff::{
    SignedDuration, Timestamp, ToSpan,
    civil::{Date, Time},
    tz::TimeZone,
};

#[derive(Debug, Clone, PartialEq)]
pub struct Schedule {
    pub start_date: Date,
    pub end_date: Option<Date>,
    pub local_time: Time,
    /// Bit 0 is Monday. Zero means the workout happens once, on `start_date`.
    pub weekday_mask: u8,
    pub is_rest_day: bool,
    pub reminder_minutes_before: Option<u32>,
    pub exceptions: Vec<Exception>,
    /// Dates that are done or have a record. They stay in the plan whatever happens to its days and its end.
    pub kept: Vec<Date>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Exception {
    pub original_date: Date,
    pub action: ExceptionAction,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ExceptionAction {
    Skip,
    Move { date: Date, time: Option<Time> },
}

/// May cross midnight, for example 22:00 to 07:00.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct QuietHours {
    pub from: Time,
    pub until: Time,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reminder {
    /// Identifies the occurrence, even after it is moved.
    pub original_date: Date,
    pub fire_at: Timestamp,
}

/// One day of a plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Occurrence {
    /// Identifies it, even after it is moved.
    pub original_date: Date,
    pub date: Date,
    pub time: Time,
    pub is_moved: bool,
    pub is_skipped: bool,
}

impl Schedule {
    /// Whether the plan itself has this date, without the kept ones.
    #[must_use]
    pub fn plans(&self, date: Date) -> bool {
        if date < self.start_date || self.end_date.is_some_and(|end| date > end) {
            return false;
        }
        if self.weekday_mask == 0 {
            return date == self.start_date;
        }
        self.weekday_mask & (1 << date.weekday().to_monday_zero_offset()) != 0
    }

    #[must_use]
    pub fn is_kept(&self, date: Date) -> bool {
        self.kept.contains(&date)
    }

    /// Whether this original date belongs to the plan, also when it was skipped or moved.
    #[must_use]
    pub fn occurs_on(&self, date: Date) -> bool {
        self.plans(date) || self.is_kept(date)
    }

    #[must_use]
    pub fn occurrence(&self, original: Date) -> Option<Occurrence> {
        if !self.occurs_on(original) {
            return None;
        }
        let exception = self.exceptions.iter().find(|e| e.original_date == original).map(|e| &e.action);
        let (date, time, is_moved) = match exception {
            Some(ExceptionAction::Move { date, time }) => (*date, time.unwrap_or(self.local_time), true),
            _ => (original, self.local_time, false),
        };
        let is_skipped = exception == Some(&ExceptionAction::Skip);
        Some(Occurrence { original_date: original, date, time, is_moved, is_skipped })
    }

    /// Everything that is shown on these days, both included. A moved workout is only on its new day.
    #[must_use]
    pub fn occurrences(&self, from: Date, to: Date) -> Vec<Occurrence> {
        let mut originals: BTreeSet<Date> = from
            .series(1.day())
            .take_while(|date| *date <= to)
            .filter(|date| self.occurs_on(*date))
            .collect();
        // A moved one can come from a date outside of these days.
        originals.extend(self.exceptions.iter().map(|e| e.original_date));
        let all = originals.into_iter().filter_map(|date| self.occurrence(date));
        all.filter(|o| (from..=to).contains(&o.date)).collect()
    }

    /// Reminders after `now` and up to `days` ahead, in order.
    #[must_use]
    pub fn reminders(
        &self,
        zone: &TimeZone,
        now: Timestamp,
        days: u32,
        quiet: Option<QuietHours>,
    ) -> Vec<Reminder> {
        let Some(before) = self.reminder_minutes_before.filter(|_| !self.is_rest_day) else {
            return Vec::new();
        };
        let today = zone.to_datetime(now).date();
        let horizon = now + SignedDuration::from_hours(24 * i64::from(days));
        // A reminder comes at most one day before its workout.
        let last = today.saturating_add((i64::from(days) + 2).days());
        let mut result: Vec<Reminder> = self
            .occurrences(today, last)
            .into_iter()
            .filter(|o| !o.is_skipped)
            .filter_map(|o| {
                let fire_at = resolve(zone, o.date, o.time)? - SignedDuration::from_mins(i64::from(before));
                let fire_at = quiet.map_or(Some(fire_at), |q| q.delay(zone, fire_at, o.date))?;
                (fire_at > now && fire_at <= horizon)
                    .then_some(Reminder { original_date: o.original_date, fire_at })
            })
            .collect();
        result.sort_by_key(|r| r.fire_at);
        result
    }
}

impl QuietHours {
    /// Moves a reminder inside quiet hours to their end. `None` when that is on a later day than the workout.
    fn delay(self, zone: &TimeZone, at: Timestamp, workout: Date) -> Option<Timestamp> {
        let local = zone.to_datetime(at);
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
        let date =
            if crosses_midnight && time >= self.from { local.date().tomorrow().ok()? } else { local.date() };
        (date <= workout).then(|| resolve(zone, date, self.until))?
    }
}

/// A time skipped by daylight saving moves forward by the skipped hour. A repeated time uses the first one.
#[must_use]
pub fn resolve(zone: &TimeZone, date: Date, time: Time) -> Option<Timestamp> {
    zone.to_ambiguous_timestamp(date.to_datetime(time)).compatible().ok()
}
