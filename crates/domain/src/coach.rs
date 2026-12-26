//! Limits for the AI coach. What a model answers is untrusted: these rules correct it or make it useless.
//! The numbers K1 to K7 are in `specs/phase-8-design.md`.

use std::ops::RangeInclusive;

use crate::ValidationError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Equipment {
    BodyWeight,
    Dumbbells,
    Gym,
}

use Equipment::{BodyWeight, Dumbbells, Gym};

/// Every built-in exercise with the least equipment that it needs. The phone has them under the same names.
pub const EXERCISES: [(&str, Equipment); 40] = [
    ("barbell-bench-press", Gym),
    ("dumbbell-bench-press", Dumbbells),
    ("incline-dumbbell-press", Gym),
    ("chest-fly", Dumbbells),
    ("push-up", BodyWeight),
    ("chest-dip", Gym),
    ("pull-up", Gym),
    ("chin-up", Gym),
    ("lat-pulldown", Gym),
    ("seated-cable-row", Gym),
    ("barbell-row", Gym),
    ("one-arm-dumbbell-row", Dumbbells),
    ("back-extension", BodyWeight),
    ("back-squat", Gym),
    ("front-squat", Gym),
    ("goblet-squat", Dumbbells),
    ("bodyweight-squat", BodyWeight),
    ("leg-press", Gym),
    ("lunge", BodyWeight),
    ("romanian-deadlift", Dumbbells),
    ("leg-extension", Gym),
    ("leg-curl", Gym),
    ("hip-thrust", BodyWeight),
    ("calf-raise", BodyWeight),
    ("overhead-press", Gym),
    ("dumbbell-shoulder-press", Dumbbells),
    ("lateral-raise", Dumbbells),
    ("front-raise", Dumbbells),
    ("rear-delt-fly", Dumbbells),
    ("face-pull", Gym),
    ("barbell-curl", Gym),
    ("dumbbell-curl", Dumbbells),
    ("hammer-curl", Dumbbells),
    ("triceps-pushdown", Gym),
    ("overhead-triceps-extension", Dumbbells),
    ("crunch", BodyWeight),
    ("hanging-leg-raise", Gym),
    ("russian-twist", BodyWeight),
    ("deadlift", Gym),
    ("kettlebell-swing", Gym),
];

pub const HEIGHT_CM: RangeInclusive<u32> = 120..=230;
pub const WEIGHT_G: RangeInclusive<i64> = 30_000..=300_000;
pub const MINUTES: RangeInclusive<u32> = 20..=120;
pub const MAX_DAYS: usize = 6;
pub const MAX_EXERCISES: usize = 8;
const FEWEST_EXERCISES: usize = 3;
const SECONDS_FOR_A_SET: u32 = 45;

pub const MAX_NAME: usize = 60;
pub const MAX_FOCUS: usize = 120;
pub const MAX_REASON: usize = 200;
pub const MAX_POINT: usize = 240;
pub const MAX_SUMMARY: usize = 800;
pub const MAX_POINTS: usize = 4;

#[must_use]
pub fn is_built_in(key: &str) -> bool {
    EXERCISES.iter().any(|(name, _)| *name == key)
}

#[must_use]
pub fn fits(key: &str, equipment: Equipment) -> bool {
    EXERCISES.iter().any(|(name, needs)| *name == key && *needs <= equipment)
}

/// K1. `weekdays`: 1 is Monday.
pub fn check_profile(
    height_cm: u32,
    weight_g: i64,
    minutes: u32,
    weekdays: &[u8],
) -> Result<(), ValidationError> {
    let wrong = |field, reason| Err(ValidationError { field, reason });
    if !HEIGHT_CM.contains(&height_cm) {
        return wrong("heightCm", "outOfRange");
    }
    if !WEIGHT_G.contains(&weight_g) {
        return wrong("bodyWeightG", "outOfRange");
    }
    if !MINUTES.contains(&minutes) {
        return wrong("minutes", "outOfRange");
    }
    let in_order = weekdays.windows(2).all(|two| two[0] < two[1]);
    let is_valid = (1..=MAX_DAYS).contains(&weekdays.len()) && weekdays.iter().all(|d| (1..=7).contains(d));
    if in_order && is_valid { Ok(()) } else { wrong("weekdays", "coachDays") }
}

/// K4. Sets, repetitions and seconds of rest.
#[must_use]
pub fn limit_target(sets: i64, reps: i64, rest_seconds: i64) -> (u32, u32, u32) {
    let limited = |value: i64, low, high| u32::try_from(value.clamp(low, high)).unwrap_or(0);
    let rest = limited(rest_seconds, 30, 300);
    (limited(sets, 1, 6), limited(reps, 1, 30), (rest + 7) / 15 * 15)
}

/// K3 and K5: how many exercises of a day stay, from the first on. The pairs are sets and seconds of rest.
#[must_use]
pub fn exercises_that_fit(targets: &[(u32, u32)], minutes: u32) -> usize {
    let mut count = targets.len().min(MAX_EXERCISES);
    let seconds = |count: usize| -> u32 {
        targets.iter().take(count).map(|(sets, rest)| sets.saturating_mul(SECONDS_FOR_A_SET + rest)).sum()
    };
    while count > FEWEST_EXERCISES && seconds(count) > minutes.saturating_mul(72) {
        count -= 1;
    }
    count
}

/// K6. The weight that may be proposed after `heaviest` was lifted.
#[must_use]
pub fn limit_weight(proposed_g: Option<i64>, heaviest_g: Option<i64>) -> Option<i64> {
    let (proposed, heaviest) = (proposed_g.filter(|g| *g > 0)?, heaviest_g?);
    let most = (heaviest.saturating_mul(105) / 100).max(heaviest.saturating_add(2_500));
    // Whole steps of 0.5 kg, as plates and dumbbells have them. The database holds up to 1000 kg.
    let most = (most - most % 500).min(1_000_000);
    Some(proposed.min(most))
}

/// K7. One line without control or invisible direction characters.
#[must_use]
pub fn plain_text(text: &str, max: usize) -> String {
    let is_hidden = |c: char| matches!(c, '\u{200b}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{feff}');
    let shown: String =
        text.chars().filter(|c| !is_hidden(*c)).map(|c| if c.is_control() { ' ' } else { c }).collect();
    let line = shown.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() <= max {
        return line;
    }
    let cut: String = line.chars().take(max.saturating_sub(1)).collect();
    format!("{}…", cut.trim_end())
}

/// K7 for a list. Empty points are dropped.
#[must_use]
pub fn plain_points(points: &[String]) -> Vec<String> {
    points.iter().map(|p| plain_text(p, MAX_POINT)).filter(|p| !p.is_empty()).take(MAX_POINTS).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_form_has_limits() {
        let field = |h, w, m, days: &[u8]| check_profile(h, w, m, days).err().map(|e| e.field);
        assert_eq!(field(170, 65_000, 60, &[1, 4]), None);
        assert_eq!(field(120, 30_000, 20, &[7]), None);
        assert_eq!(field(230, 300_000, 120, &[1, 2, 3, 4, 5, 6]), None);
        assert_eq!(field(119, 65_000, 60, &[1]), Some("heightCm"));
        assert_eq!(field(170, 300_001, 60, &[1]), Some("bodyWeightG"));
        assert_eq!(field(170, 65_000, 121, &[1]), Some("minutes"));
        for days in [&[][..], &[0], &[8], &[1, 1], &[4, 1], &[1, 2, 3, 4, 5, 6, 7]] {
            assert_eq!(field(170, 65_000, 60, days), Some("weekdays"), "{days:?}");
        }
    }

    #[test]
    fn exercises_need_their_equipment() {
        assert!(fits("push-up", BodyWeight) && fits("push-up", Gym));
        assert!(fits("goblet-squat", Dumbbells) && !fits("goblet-squat", BodyWeight));
        assert!(!fits("deadlift", Dumbbells) && !fits("invented", Gym));
        let mut keys: Vec<&str> = EXERCISES.iter().map(|e| e.0).collect();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), 40);
        for equipment in [BodyWeight, Dumbbells, Gym] {
            assert!(EXERCISES.iter().filter(|e| fits(e.0, equipment)).count() >= FEWEST_EXERCISES);
        }
    }

    #[test]
    fn numbers_go_to_the_nearest_limit() {
        assert_eq!(limit_target(3, 10, 90), (3, 10, 90));
        assert_eq!(limit_target(50, 500, 9_000), (6, 30, 300));
        assert_eq!(limit_target(-1, 0, 0), (1, 1, 30));
        assert_eq!(limit_target(3, 10, 100), (3, 10, 105));
        assert_eq!(limit_target(i64::MIN, i64::MAX, i64::MAX), (1, 30, 300));
    }

    #[test]
    fn a_day_fits_the_time() {
        // Each takes 3 × 135 seconds, which is 6.75 minutes.
        let day = [(3, 90); 10];
        assert_eq!(exercises_that_fit(&day, 60), 8);
        assert_eq!(exercises_that_fit(&day, 30), 5);
        assert_eq!(exercises_that_fit(&[(6, 300); 5], 20), 3);
        assert_eq!(exercises_that_fit(&day[..2], 20), 2);
        assert_eq!(exercises_that_fit(&[], 20), 0);
    }

    #[test]
    fn a_weight_grows_slowly() {
        assert_eq!(limit_weight(Some(200_000), Some(60_000)), Some(63_000));
        assert_eq!(limit_weight(Some(20_000), Some(10_000)), Some(12_500));
        assert_eq!(limit_weight(Some(200_000), Some(62_500)), Some(65_500));
        assert_eq!(limit_weight(Some(61_250), Some(60_000)), Some(61_250));
        assert_eq!(limit_weight(Some(50_000), Some(60_000)), Some(50_000));
        assert_eq!(limit_weight(Some(i64::MAX), Some(1_000_000)), Some(1_000_000));
        assert_eq!(limit_weight(Some(50_000), None), None);
        assert_eq!(limit_weight(Some(0), Some(60_000)), None);
        assert_eq!(limit_weight(None, Some(60_000)), None);
    }

    #[test]
    fn texts_are_plain_and_short() {
        assert_eq!(plain_text(" Đẩy\n\tngực \u{202e}abc\u{0} ", 60), "Đẩy ngực abc");
        assert_eq!(plain_text("aaaa bbbb", 6), "aaaa…");
        assert_eq!(plain_text(&"đ".repeat(300), 60).chars().count(), 60);
        let many: Vec<String> = ["", "a", "b", "c", "d", "e"].map(String::from).into();
        assert_eq!(plain_points(&many), ["a", "b", "c", "d"]);
    }
}
