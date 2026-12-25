#![allow(clippy::unwrap_used, clippy::expect_used)]
mod common;

use common::storage;
use fitness_domain::schedule::Schedule;
use fitness_mobile_core::reminders::{cancel_schedule, rebuild, save_schedule};
use jiff::{Timestamp, tz::TimeZone};
use tempfile::TempDir;
use uuid::Uuid;

const ID: Uuid = Uuid::from_u128(7);

fn ms(text: &str) -> i64 {
    text.parse::<Timestamp>().unwrap().as_millisecond()
}

fn zone(name: &str) -> TimeZone {
    TimeZone::get(name).unwrap()
}

fn daily(time: &str) -> Schedule {
    Schedule {
        start_date: "2027-01-01".parse().unwrap(),
        end_date: None,
        local_time: format!("{time}:00").parse().unwrap(),
        weekday_mask: 127,
        is_rest_day: false,
        reminder_minutes_before: Some(0),
        exceptions: vec![],
    }
}

#[tokio::test]
async fn editing_replaces_every_alarm() {
    let dir = TempDir::new().unwrap();
    let store = storage(&dir).await;
    let now = ms("2027-01-04T00:00:00Z");
    save_schedule(&store, ID, "Gym", &daily("18:00"), now).await.unwrap();
    let before = rebuild(&store, &zone("Asia/Ho_Chi_Minh"), now, None).await.unwrap();
    assert_eq!(before.len(), 14);
    assert_eq!(rebuild(&store, &zone("Asia/Ho_Chi_Minh"), now, None).await.unwrap(), before);

    save_schedule(&store, ID, "Gym", &daily("19:00"), now).await.unwrap();
    let after = rebuild(&store, &zone("Asia/Ho_Chi_Minh"), now, None).await.unwrap();
    assert_eq!(after.len(), 14);
    assert!(after.iter().zip(&before).all(|(a, b)| a.alarm_id == b.alarm_id));
    assert!(after.iter().zip(&before).all(|(a, b)| a.fire_at_ms == b.fire_at_ms + 3_600_000));

    cancel_schedule(&store, ID, now).await.unwrap();
    assert!(rebuild(&store, &zone("Asia/Ho_Chi_Minh"), now, None).await.unwrap().is_empty());
}

#[tokio::test]
async fn a_new_time_zone_keeps_the_local_time() {
    let dir = TempDir::new().unwrap();
    let store = storage(&dir).await;
    let now = ms("2027-01-04T00:00:00Z");
    save_schedule(&store, ID, "Gym", &daily("18:00"), now).await.unwrap();
    let home = rebuild(&store, &zone("Asia/Ho_Chi_Minh"), now, None).await.unwrap();
    let away = rebuild(&store, &zone("America/New_York"), now, None).await.unwrap();
    assert_eq!(home[0].fire_at_ms, ms("2027-01-04T11:00:00Z"));
    assert_eq!(away[0].fire_at_ms, ms("2027-01-04T23:00:00Z"));
    let ids: std::collections::HashSet<_> = away.iter().map(|a| a.alarm_id).collect();
    assert_eq!(ids.len(), away.len());
}

#[tokio::test]
async fn a_reminder_that_may_still_be_waiting_stays_in_the_list() {
    let dir = TempDir::new().unwrap();
    let store = storage(&dir).await;
    let zone = zone("Asia/Ho_Chi_Minh");
    save_schedule(&store, ID, "Gym", &daily("18:00"), 0).await.unwrap();
    let due = ms("2027-01-04T11:00:00Z");
    let planned = rebuild(&store, &zone, due - 60_000, None).await.unwrap();
    let soon_after = rebuild(&store, &zone, due + 10 * 60_000, None).await.unwrap();
    assert_eq!(soon_after[0], planned[0]);
    let much_later = rebuild(&store, &zone, due + 61 * 60_000, None).await.unwrap();
    assert_eq!(much_later[0], planned[1]);
}
