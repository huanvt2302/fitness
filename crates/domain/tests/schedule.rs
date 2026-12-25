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
        kept: vec![],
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
    // It would come the morning after the workout.
    assert!(fires(&late, HO_CHI_MINH, "2027-01-04T00:00:00Z", 1, quiet).is_empty());
}

#[test]
fn kept_dates_stay_outside_of_the_days_and_the_end() {
    let mut plan = plan();
    plan.end_date = Some(day("2027-01-06"));
    plan.kept = vec![day("2027-01-02"), day("2027-01-05"), day("2027-01-06"), day("2027-01-20")];
    plan.exceptions = vec![
        Exception {
            original_date: day("2027-01-20"),
            action: ExceptionAction::Move { date: day("2027-01-09"), time: None },
        },
        // Neither planned nor kept, so it means nothing.
        Exception {
            original_date: day("2027-01-13"),
            action: ExceptionAction::Move { date: day("2027-01-09"), time: None },
        },
    ];
    let seen: Vec<_> = plan
        .occurrences(day("2027-01-01"), day("2027-01-31"))
        .into_iter()
        .map(|o| (o.original_date.day(), o.date.day(), o.is_moved))
        .collect();
    assert_eq!(seen, [(2, 2, false), (4, 4, false), (5, 5, false), (6, 6, false), (20, 9, true)]);
    assert_eq!(plan.occurrences(day("2027-01-20"), day("2027-01-20")), []);
}

proptest::proptest! {
    /// The plan and its reminders name the same workouts.
    #[test]
    fn reminders_are_the_workouts_of_the_plan(
        mask in 0u8..128, start in -10i64..10, length in proptest::option::of(0i64..20), hour in 0i8..24,
        before in 0u32..1440, skip in 0i64..14, from in 0i64..14, to in 0i64..14,
        zone in proptest::sample::select(vec![HO_CHI_MINH, NEW_YORK, "Pacific/Kiritimati"]),
    ) {
        let monday = day("2027-03-08");
        let on = |days: i64| monday.saturating_add(jiff::ToSpan::days(days));
        let moved = ExceptionAction::Move { date: on(to), time: None };
        let mut exceptions = vec![Exception { original_date: on(skip), action: ExceptionAction::Skip }];
        if from != skip {
            exceptions.push(Exception { original_date: on(from), action: moved });
        }
        let plan = Schedule {
            start_date: on(start),
            end_date: length.map(|days| on(start + days)),
            local_time: Time::constant(hour, 30, 0, 0),
            weekday_mask: mask,
            is_rest_day: false,
            reminder_minutes_before: Some(before),
            exceptions,
            kept: vec![],
        };
        let zone = TimeZone::get(zone).unwrap();
        let now = zone.to_timestamp(monday.to_datetime(Time::midnight())).unwrap();
        let mut expected: Vec<Date> = plan
            .occurrences(monday, on(20))
            .into_iter()
            .filter(|o| !o.is_skipped)
            .filter(|o| {
                let start = zone.to_timestamp(o.date.to_datetime(o.time)).unwrap();
                let fire = start - jiff::SignedDuration::from_mins(i64::from(before));
                fire > now && fire <= now + jiff::SignedDuration::from_hours(14 * 24)
            })
            .map(|o| o.original_date)
            .collect();
        let mut found: Vec<Date> =
            plan.reminders(&zone, now, 14, None).into_iter().map(|r| r.original_date).collect();
        expected.sort();
        found.sort();
        proptest::prop_assert_eq!(found, expected);
    }
}
