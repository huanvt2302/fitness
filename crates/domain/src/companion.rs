//! The animal that grows with regular training (F26). Rest costs nothing, and losing weight earns no level.

use std::collections::{BTreeMap, BTreeSet};

use jiff::civil::Date;

use crate::{personal::BmiClass, progress::week_start};

/// More days in a week earn nothing more, so that nobody trains too much for an animal.
pub const DAYS: u32 = 2;
/// Good weeks until the next animal.
const CHAPTER: u32 = 12;
/// Good weeks within a chapter at which each stage begins.
const STAGES: [u32; 3] = [0, 3, 7];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Species {
    Squirrel,
    Fox,
    Raccoon,
    Bear,
    Wolf,
    Tiger,
    Dragon,
}

/// `stage`: 1 to 3.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Form {
    pub species: Species,
    pub stage: u8,
    pub level: u32,
}

const fn starter(class: Option<BmiClass>) -> Species {
    match class {
        Some(BmiClass::Under) => Species::Squirrel,
        Some(BmiClass::Normal) | None => Species::Fox,
        Some(BmiClass::Over) => Species::Raccoon,
        Some(BmiClass::High) => Species::Bear,
    }
}

const fn distance(class: BmiClass) -> u8 {
    match class {
        BmiClass::Normal => 0,
        BmiClass::Under | BmiClass::Over => 1,
        BmiClass::High => 2,
    }
}

/// The range that counts: a new one only when it is closer to normal. Without a BMI nothing is kept.
#[must_use]
pub fn kept_class(kept: Option<BmiClass>, now: Option<BmiClass>) -> Option<BmiClass> {
    match (kept, now) {
        (Some(kept), Some(now)) if distance(now) >= distance(kept) => Some(kept),
        _ => now,
    }
}

/// How many weeks had workouts on enough days, and the days of the week of `today`.
#[must_use]
pub fn weeks(dates: impl IntoIterator<Item = Date>, today: Date) -> (u32, u32) {
    let mut weeks: BTreeMap<Date, BTreeSet<Date>> = BTreeMap::new();
    for date in dates {
        weeks.entry(week_start(date)).or_default().insert(date);
    }
    let count = |days: &BTreeSet<Date>| u32::try_from(days.len()).unwrap_or(u32::MAX);
    let good = weeks.values().filter(|days| count(days) >= DAYS).count();
    (u32::try_from(good).unwrap_or(u32::MAX), weeks.get(&week_start(today)).map_or(0, count))
}

#[must_use]
pub const fn level(good_weeks: u32) -> u32 {
    good_weeks.saturating_add(1)
}

/// Every form in order, with the level at which it begins. The first one begins at level 1.
#[must_use]
pub fn path(class: Option<BmiClass>) -> Vec<Form> {
    let animals = [starter(class), Species::Wolf, Species::Tiger, Species::Dragon];
    (0..)
        .zip(animals)
        .flat_map(|(chapter, species)| {
            (1..).zip(STAGES).map(move |(stage, weeks)| Form {
                species,
                stage,
                level: level(chapter * CHAPTER + weeks),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    #[test]
    fn a_week_counts_once_from_the_second_day_on() {
        let today = date(2027, 1, 6);
        assert_eq!(weeks([], today), (0, 0));
        // Two workouts on one day are one day. Sunday belongs to the week before.
        assert_eq!(weeks([today, today, date(2027, 1, 3)], today), (0, 1));
        assert_eq!(weeks([date(2027, 1, 4), today], today), (1, 2));
        let every_day = (4..=10).map(|day| date(2027, 1, day));
        assert_eq!(weeks(every_day.chain([date(2026, 12, 1), date(2026, 12, 6)]), today), (2, 7));
    }

    #[test]
    fn an_animal_grows_and_another_follows() {
        let path = path(Some(BmiClass::High));
        let levels: Vec<u32> = path.iter().map(|form| form.level).collect();
        assert_eq!(levels, [1, 4, 8, 13, 16, 20, 25, 28, 32, 37, 40, 44]);
        assert_eq!((path[0].species, path[2].stage), (Species::Bear, 3));
        assert_eq!((path[3].species, path[3].stage), (Species::Wolf, 1));
        assert_eq!(path[11].species, Species::Dragon);
        assert_eq!(super::path(None)[0].species, Species::Fox);
    }

    #[test]
    fn the_range_changes_only_toward_normal() {
        use BmiClass::{High, Normal, Over, Under};
        for (kept, now, wanted) in [
            (None, Some(High), Some(High)),
            (Some(High), Some(Over), Some(Over)),
            (Some(Over), Some(Normal), Some(Normal)),
            (Some(Under), Some(Normal), Some(Normal)),
            (Some(Normal), Some(High), Some(Normal)),
            (Some(Over), Some(Under), Some(Over)),
            (Some(Over), Some(High), Some(Over)),
            (Some(Over), None, None),
        ] {
            assert_eq!(kept_class(kept, now), wanted, "{kept:?} {now:?}");
        }
    }
}
