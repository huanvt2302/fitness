#![allow(clippy::unwrap_used, clippy::expect_used)]
mod common;

use chrono::{DateTime, Utc};
use chrono_tz::{America::New_York, Asia::Ho_Chi_Minh};
use common::storage;
use fitness_domain::schedule::Schedule;
use fitness_mobile_core::reminders::{cancel_schedule, rebuild, save_schedule};
use tempfile::TempDir;
use uuid::Uuid;

const ID: Uuid = Uuid::from_u128(7);

fn ms(text: &str) -> i64 {
    text.parse::<DateTime<Utc>>().unwrap().timestamp_millis()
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
    let before = rebuild(&store, Ho_Chi_Minh, now, None).await.unwrap();
    assert_eq!(before.len(), 14);
    assert_eq!(rebuild(&store, Ho_Chi_Minh, now, None).await.unwrap(), before);

    save_schedule(&store, ID, "Gym", &daily("19:00"), now).await.unwrap();
    let after = rebuild(&store, Ho_Chi_Minh, now, None).await.unwrap();
    assert_eq!(after.len(), 14);
    assert!(after.iter().zip(&before).all(|(a, b)| a.alarm_id == b.alarm_id));
    assert!(after.iter().zip(&before).all(|(a, b)| a.fire_at_ms == b.fire_at_ms + 3_600_000));

    cancel_schedule(&store, ID, now).await.unwrap();
    assert!(rebuild(&store, Ho_Chi_Minh, now, None).await.unwrap().is_empty());
}

#[tokio::test]
async fn a_new_time_zone_keeps_the_local_time() {
    let dir = TempDir::new().unwrap();
    let store = storage(&dir).await;
    let now = ms("2027-01-04T00:00:00Z");
    save_schedule(&store, ID, "Gym", &daily("18:00"), now).await.unwrap();
    let home = rebuild(&store, Ho_Chi_Minh, now, None).await.unwrap();
    let away = rebuild(&store, New_York, now, None).await.unwrap();
    assert_eq!(home[0].fire_at_ms, ms("2027-01-04T11:00:00Z"));
    assert_eq!(away[0].fire_at_ms, ms("2027-01-04T23:00:00Z"));
    let ids: std::collections::HashSet<_> = away.iter().map(|a| a.alarm_id).collect();
    assert_eq!(ids.len(), away.len());
}
