#![allow(clippy::unwrap_used, clippy::expect_used)]
use fitness_domain::schedule::{Exception, ExceptionAction, QuietHours, Schedule};
use jiff::{
    Timestamp,
    civil::{Date, Time},
    tz::TimeZone,
};

const HO_CHI_MINH: &str = "Asia/Ho_Chi_Minh";
const NEW_YORK: &str = "America/New_York";

fn day(text: &str) -> Date {
    text.parse().unwrap()
}
fn time(text: &str) -> Time {
    text.parse().unwrap()
}
fn utc(text: &str) -> Timestamp {
    text.parse().unwrap()
}
/// Monday, Wednesday and Friday at 18:00 with a reminder 30 minutes before.
fn plan() -> Schedule {
    Schedule {
        start_date: day("2027-01-04"),
        end_date: None,
        local_time: time("18:00"),
        weekday_mask: 0b001_0101,
        is_rest_day: false,
        reminder_minutes_before: Some(30),
        exceptions: vec![],
    }
}
fn fires(plan: &Schedule, zone: &str, now: &str, days: u32, quiet: Option<QuietHours>) -> Vec<String> {
    plan.reminders(&TimeZone::get(zone).unwrap(), utc(now), days, quiet)
        .iter()
        .map(|r| r.fire_at.strftime("%Y-%m-%dT%H:%M").to_string())
        .collect()
}

#[test]
fn repeats_on_selected_days_in_local_time() {
    assert_eq!(
        fires(&plan(), HO_CHI_MINH, "2027-01-04T00:00:00Z", 7, None),
        ["2027-01-04T10:30", "2027-01-06T10:30", "2027-01-08T10:30"]
    );
}

#[test]
fn past_reminders_are_left_out() {
    assert_eq!(fires(&plan(), HO_CHI_MINH, "2027-01-04T10:30:00Z", 3, None), ["2027-01-06T10:30"]);
}

#[test]
fn rest_days_and_disabled_reminders_are_silent() {
    let mut rest = plan();
    rest.is_rest_day = true;
    assert!(fires(&rest, HO_CHI_MINH, "2027-01-04T00:00:00Z", 14, None).is_empty());
    let mut off = plan();
    off.reminder_minutes_before = None;
    assert!(fires(&off, HO_CHI_MINH, "2027-01-04T00:00:00Z", 14, None).is_empty());
}

#[test]
fn single_occurrence_and_end_date() {
    let mut once = plan();
    once.weekday_mask = 0;
    assert_eq!(fires(&once, HO_CHI_MINH, "2027-01-01T00:00:00Z", 14, None), ["2027-01-04T10:30"]);
    let mut ends = plan();
    ends.end_date = Some(day("2027-01-06"));
    assert_eq!(fires(&ends, HO_CHI_MINH, "2027-01-04T00:00:00Z", 14, None).len(), 2);
}

#[test]
fn skipped_and_moved_workouts() {
    let mut changed = plan();
    changed.exceptions = vec![
        Exception { original_date: day("2027-01-04"), action: ExceptionAction::Skip },
        Exception {
            original_date: day("2027-01-06"),
            action: ExceptionAction::Move { date: day("2027-01-07"), time: Some(time("07:00")) },
        },
    ];
    assert_eq!(
        fires(&changed, HO_CHI_MINH, "2027-01-04T00:00:00Z", 6, None),
        ["2027-01-06T23:30", "2027-01-08T10:30"]
    );
    // Still found when the original date has passed.
    assert_eq!(fires(&changed, HO_CHI_MINH, "2027-01-06T20:00:00Z", 1, None), ["2027-01-06T23:30"]);
}

#[test]
fn local_time_is_kept_after_moving_time_zone() {
    assert_eq!(fires(&plan(), NEW_YORK, "2027-01-04T00:00:00Z", 2, None), ["2027-01-04T22:30"]);
}

#[test]
fn daylight_saving_keeps_the_local_time() {
    // New York changes to summer time on 2027-03-14.
    assert_eq!(
        fires(&plan(), NEW_YORK, "2027-03-12T12:00:00Z", 4, None),
        ["2027-03-12T22:30", "2027-03-15T21:30"]
    );
    let mut skipped_hour = plan();
    skipped_hour.weekday_mask = 0b100_0000;
    skipped_hour.local_time = time("02:30");
    skipped_hour.reminder_minutes_before = Some(0);
    assert_eq!(fires(&skipped_hour, NEW_YORK, "2027-03-13T12:00:00Z", 2, None), ["2027-03-14T07:30"]);
}

#[test]
fn quiet_hours_delay_the_reminder() {
    let mut early = plan();
    early.local_time = time("06:00");
    let quiet = Some(QuietHours { from: time("22:00"), until: time("07:00") });
    assert_eq!(fires(&early, HO_CHI_MINH, "2027-01-03T12:00:00Z", 1, quiet), ["2027-01-04T00:00"]);
    let mut late = plan();
    late.local_time = time("23:00");
    assert_eq!(fires(&late, HO_CHI_MINH, "2027-01-04T00:00:00Z", 1, quiet), ["2027-01-05T00:00"]);
}
