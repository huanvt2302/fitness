use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

pub const MAX_TITLE_CHARS: usize = 100;
pub const MAX_NOTES_CHARS: usize = 2000;
/// Longer sessions are almost always a forgotten timer.
pub const MAX_ACTIVITY_MS: i64 = 48 * 60 * 60 * 1000;
const MAX_DISTANCE_M: f64 = 1_000_000.0;

macro_rules! text_enum {
    ($(#[$meta:meta])* $name:ident { $($variant:ident => $text:literal),+ $(,)? }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
        #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
        pub enum $name { $($variant),+ }

        impl $name {
            #[must_use]
            pub fn as_str(self) -> &'static str {
                match self { $(Self::$variant => $text),+ }
            }
            #[must_use]
            pub fn parse(text: &str) -> Option<Self> {
                match text { $($text => Some(Self::$variant),)+ _ => None }
            }
        }
    };
}

text_enum!(ActivityType {
    Gym => "GYM", Running => "RUNNING", Walking => "WALKING",
    Cycling => "CYCLING", Swimming => "SWIMMING", Other => "OTHER",
});

text_enum!(DataSource {
    Manual => "MANUAL", Timer => "TIMER", Gym => "GYM",
    Gps => "GPS", HealthConnect => "HEALTH_CONNECT",
});

#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("{field}: {reason}")]
pub struct ValidationError {
    pub field: &'static str,
    /// Stable identifier used as a translation key.
    pub reason: &'static str,
}

impl ValidationError {
    pub(crate) const fn new(field: &'static str, reason: &'static str) -> Self {
        Self { field, reason }
    }
}

/// Unvalidated input. `None` means the value is not available, which is different from zero.
#[derive(Debug, Clone, PartialEq)]
pub struct NewActivity {
    pub activity_type: ActivityType,
    pub source: DataSource,
    pub title: Option<String>,
    pub started_at_ms: i64,
    pub ended_at_ms: i64,
    pub utc_offset_minutes: i32,
    pub active_ms: i64,
    pub distance_m: Option<f64>,
    pub avg_heart_rate_bpm: Option<u16>,
    pub notes: Option<String>,
}

/// A completed activity whose values have been checked.
#[derive(Debug, Clone, PartialEq)]
pub struct Activity {
    pub id: Uuid,
    pub data: NewActivity,
}

impl Activity {
    pub fn new(id: Uuid, mut data: NewActivity) -> Result<Self, ValidationError> {
        data.title = clean(data.title);
        data.notes = clean(data.notes);
        if data.title.as_ref().is_some_and(|t| t.chars().count() > MAX_TITLE_CHARS) {
            return Err(ValidationError::new("title", "tooLong"));
        }
        if data.notes.as_ref().is_some_and(|t| t.chars().count() > MAX_NOTES_CHARS) {
            return Err(ValidationError::new("notes", "tooLong"));
        }
        if !(-18 * 60..=18 * 60).contains(&data.utc_offset_minutes) {
            return Err(ValidationError::new("utcOffsetMinutes", "outOfRange"));
        }
        let elapsed = data
            .ended_at_ms
            .checked_sub(data.started_at_ms)
            .ok_or(ValidationError::new("endedAt", "outOfRange"))?;
        if elapsed < 0 {
            return Err(ValidationError::new("endedAt", "beforeStart"));
        }
        if elapsed > MAX_ACTIVITY_MS {
            return Err(ValidationError::new("endedAt", "tooLong"));
        }
        if data.active_ms < 0 || data.active_ms > elapsed {
            return Err(ValidationError::new("activeMs", "outOfRange"));
        }
        if data.distance_m.is_some_and(|d| !d.is_finite() || !(0.0..=MAX_DISTANCE_M).contains(&d)) {
            return Err(ValidationError::new("distanceM", "outOfRange"));
        }
        if data.avg_heart_rate_bpm.is_some_and(|b| !(20..=260).contains(&b)) {
            return Err(ValidationError::new("avgHeartRateBpm", "outOfRange"));
        }
        Ok(Self { id, data })
    }

    /// The calendar day the user experienced, as `YYYY-MM-DD`.
    #[must_use]
    pub fn local_date(&self) -> String {
        local_date(self.data.started_at_ms, self.data.utc_offset_minutes)
    }
}

#[must_use]
pub fn local_date(epoch_ms: i64, utc_offset_minutes: i32) -> String {
    let shifted = epoch_ms.saturating_add(i64::from(utc_offset_minutes) * 60_000);
    jiff::Timestamp::from_millisecond(shifted).map_or_else(
        |_| "1970-01-01".to_owned(),
        |t| jiff::tz::TimeZone::UTC.to_datetime(t).date().to_string(),
    )
}

/// Extra checks for what a person enters by hand.
pub fn check_entry(data: &NewActivity, now_ms: i64) -> Result<(), ValidationError> {
    if data.active_ms < 60_000 {
        return Err(ValidationError::new("activeMs", "tooShort"));
    }
    if data.started_at_ms > now_ms.saturating_add(5 * 60_000) {
        return Err(ValidationError::new("startedAt", "inFuture"));
    }
    Ok(())
}

fn clean(text: Option<String>) -> Option<String> {
    text.map(|t| t.trim().to_owned()).filter(|t| !t.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input() -> NewActivity {
        NewActivity {
            activity_type: ActivityType::Gym,
            source: DataSource::Manual,
            title: Some("  Legs ".into()),
            started_at_ms: 1_700_000_000_000,
            ended_at_ms: 1_700_003_600_000,
            utc_offset_minutes: 420,
            active_ms: 3_000_000,
            distance_m: None,
            avg_heart_rate_bpm: None,
            notes: Some("   ".into()),
        }
    }

    fn error(change: impl FnOnce(&mut NewActivity)) -> &'static str {
        let mut data = input();
        change(&mut data);
        Activity::new(Uuid::nil(), data).unwrap_err().field
    }

    #[test]
    fn missing_metrics_are_kept_as_missing() {
        let activity = Activity::new(Uuid::nil(), input()).unwrap();
        assert_eq!(activity.data.distance_m, None);
        assert_eq!(activity.data.title.as_deref(), Some("Legs"));
        assert_eq!(activity.data.notes, None);
    }

    #[test]
    fn invalid_values_name_their_field() {
        assert_eq!(error(|d| d.ended_at_ms = d.started_at_ms - 1), "endedAt");
        assert_eq!(error(|d| d.ended_at_ms = d.started_at_ms + MAX_ACTIVITY_MS + 1), "endedAt");
        assert_eq!(error(|d| d.active_ms = 3_600_001), "activeMs");
        assert_eq!(error(|d| d.active_ms = -1), "activeMs");
        assert_eq!(error(|d| d.distance_m = Some(f64::NAN)), "distanceM");
        assert_eq!(error(|d| d.distance_m = Some(-1.0)), "distanceM");
        assert_eq!(error(|d| d.avg_heart_rate_bpm = Some(5)), "avgHeartRateBpm");
        assert_eq!(error(|d| d.title = Some("x".repeat(101))), "title");
        assert_eq!(error(|d| d.started_at_ms = i64::MIN), "endedAt");
    }

    #[test]
    fn local_day_follows_the_offset() {
        // 2023-11-14T22:13:20Z is already the next day in Vietnam.
        assert_eq!(local_date(1_700_000_000_000, 0), "2023-11-14");
        assert_eq!(local_date(1_700_000_000_000, 420), "2023-11-15");
    }

    #[test]
    fn an_entry_lasts_a_minute_and_does_not_start_later() {
        let mut data = input();
        let now = data.started_at_ms - 5 * 60_000;
        assert_eq!(check_entry(&data, now), Ok(()));
        assert_eq!(check_entry(&data, now - 1).unwrap_err().field, "startedAt");
        data.active_ms = 59_999;
        assert_eq!(check_entry(&data, now).unwrap_err().reason, "tooShort");
    }

    #[test]
    fn names_round_trip() {
        for kind in [ActivityType::Gym, ActivityType::Running, ActivityType::Other] {
            assert_eq!(ActivityType::parse(kind.as_str()), Some(kind));
        }
        assert_eq!(DataSource::parse("HEALTH_CONNECT"), Some(DataSource::HealthConnect));
        assert_eq!(DataSource::parse("health"), None);
    }
}
