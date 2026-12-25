//! Rules for records imported from other apps.

use serde::{Deserialize, Serialize};

use crate::activity::{ActivityType, DataSource};

/// Starting value, to be checked against real watch data in F10.
pub const OVERLAP_THRESHOLD: f64 = 0.5;

/// What the app may read. The order is the one in which the names are stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum HealthType {
    Distance,
    Exercise,
    HeartRate,
    Steps,
}

impl HealthType {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Distance => "DISTANCE",
            Self::Exercise => "EXERCISE",
            Self::HeartRate => "HEART_RATE",
            Self::Steps => "STEPS",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExternalExercise {
    pub external_id: String,
    pub source_package: String,
    /// The name of the app, when Android lets this app see it.
    #[serde(default)]
    pub source_name: Option<String>,
    pub source_device: Option<String>,
    #[serde(default, rename = "deviceKind")]
    pub source_device_kind: Option<String>,
    pub activity_type: ActivityType,
    pub title: Option<String>,
    pub start_ms: i64,
    pub end_ms: i64,
    pub utc_offset_minutes: i32,
    pub modified_ms: i64,
    pub distance_m: Option<f64>,
    pub avg_heart_rate_bpm: Option<u16>,
}

/// What the overlap rule needs to know about a session.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SessionSpan {
    pub activity_type: ActivityType,
    pub source: DataSource,
    pub start_ms: i64,
    pub end_ms: i64,
    pub metric_count: u8,
}

#[must_use]
pub fn is_same_activity(a: &SessionSpan, b: &SessionSpan) -> bool {
    let compatible = a.activity_type == b.activity_type
        || a.activity_type == ActivityType::Other
        || b.activity_type == ActivityType::Other;
    let shared = a.end_ms.min(b.end_ms) - a.start_ms.max(b.start_ms);
    let shorter = (a.end_ms - a.start_ms).min(b.end_ms - b.start_ms);
    // The person made both own records, so neither may vanish.
    let imported = a.source == DataSource::HealthConnect || b.source == DataSource::HealthConnect;
    imported && compatible && shorter > 0 && shared as f64 >= OVERLAP_THRESHOLD * shorter as f64
}

/// True when `new` should be counted instead of `existing`.
/// Sessions recorded in FitnessCircle win, then the one with more metrics, then the earlier import.
#[must_use]
pub fn replaces(new: &SessionSpan, existing: &SessionSpan) -> bool {
    let own = |s: &SessionSpan| s.source != DataSource::HealthConnect;
    match (own(new), own(existing)) {
        (true, false) => true,
        (false, true) | (true, true) => false,
        (false, false) => new.metric_count > existing.metric_count,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn span(source: DataSource, start: i64, end: i64, metrics: u8) -> SessionSpan {
        SessionSpan {
            activity_type: ActivityType::Running,
            source,
            start_ms: start * 60_000,
            end_ms: end * 60_000,
            metric_count: metrics,
        }
    }

    #[test]
    fn overlap_uses_the_shorter_session() {
        let run = span(DataSource::HealthConnect, 0, 60, 1);
        assert!(is_same_activity(&run, &span(DataSource::HealthConnect, 50, 60, 1)));
        assert!(is_same_activity(&run, &span(DataSource::HealthConnect, 50, 70, 1)));
        assert!(!is_same_activity(&run, &span(DataSource::HealthConnect, 51, 71, 1)));
        assert!(!is_same_activity(&run, &span(DataSource::HealthConnect, 60, 90, 1)));
        assert!(!is_same_activity(&run, &span(DataSource::HealthConnect, 30, 30, 1)));
        let own = [DataSource::Gps, DataSource::Manual].map(|source| span(source, 0, 60, 1));
        assert!(!is_same_activity(&own[0], &own[1]));
        assert!(is_same_activity(&run, &own[1]));
        let mut swim = span(DataSource::HealthConnect, 0, 60, 1);
        swim.activity_type = ActivityType::Swimming;
        assert!(!is_same_activity(&run, &swim));
    }

    #[test]
    fn own_recording_wins_then_metrics() {
        let own = span(DataSource::Gps, 0, 60, 0);
        let rich = span(DataSource::HealthConnect, 0, 60, 2);
        let poor = span(DataSource::HealthConnect, 0, 60, 1);
        assert!(!replaces(&rich, &own));
        assert!(replaces(&own, &rich));
        assert!(replaces(&rich, &poor));
        assert!(!replaces(&poor, &rich));
        assert!(!replaces(&poor, &poor));
    }
}
