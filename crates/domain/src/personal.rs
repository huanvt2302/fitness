//! What a person tells about themselves, the body mass index, and ready-made plans (F25).

use std::ops::RangeInclusive;

use crate::{
    ValidationError,
    coach::{self, Equipment},
};

pub const AGE: RangeInclusive<u32> = 18..=100;
pub const REMINDER_MINUTES: RangeInclusive<u32> = 0..=1440;
/// From this age on, the gentle plan is suggested.
const GENTLE_AGE: u32 = 65;
/// From this BMI on, in tenths, the gentle plan is suggested.
const GENTLE_BMI: u32 = 300;

/// Limits for Asian adults (WHO 2000). A rough guide, not a judgement and not a diagnosis.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BmiClass {
    Under,
    Normal,
    Over,
    High,
}

/// In tenths, rounded. The heights and weights that the app accepts always give a result.
#[must_use]
pub fn bmi_tenths(height_cm: u32, weight_g: i64) -> Option<u32> {
    let square = i64::from(height_cm).pow(2);
    // kg / m² × 10 = g × 100 / cm²
    let tenths = weight_g.checked_mul(100)?.checked_add(square / 2)?.checked_div(square)?;
    u32::try_from(tenths).ok()
}

#[must_use]
pub fn bmi_class(tenths: u32) -> BmiClass {
    match tenths {
        ..185 => BmiClass::Under,
        185..230 => BmiClass::Normal,
        230..250 => BmiClass::Over,
        250.. => BmiClass::High,
    }
}

/// None or some of the seven days, in order. A plan needs a day of rest.
pub fn check_weekdays(weekdays: &[u8]) -> Result<(), ValidationError> {
    let in_order = weekdays.windows(2).all(|two| two[0] < two[1]);
    if in_order && weekdays.len() <= coach::MAX_DAYS && weekdays.iter().all(|day| (1..=7).contains(day)) {
        Ok(())
    } else {
        Err(ValidationError { field: "weekdays", reason: "coachDays" })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Goal {
    Fitness,
    Muscle,
    Strength,
    LoseWeight,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Beginner,
    Intermediate,
    Advanced,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Muscle {
    Chest,
    Back,
    Legs,
    Shoulders,
    Arms,
    Core,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProgramKey {
    Gentle,
    Start,
    Build,
    Strength,
    Circuit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DayKind {
    FullA,
    FullB,
    Upper,
    Lower,
}

/// What a plan is made for. Everything that the person left out has a careful value.
#[derive(Debug, Clone)]
pub struct Wishes {
    pub age: Option<u32>,
    pub bmi_tenths: Option<u32>,
    pub goal: Goal,
    pub level: Level,
    pub equipment: Equipment,
    pub minutes: u32,
    pub weekdays: Vec<u8>,
    pub muscles: Vec<Muscle>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub exercise: &'static str,
    pub sets: u32,
    pub reps: u32,
    pub rest_seconds: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Day {
    pub weekday: u8,
    pub kind: DayKind,
    pub targets: Vec<Target>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Program {
    pub key: ProgramKey,
    pub is_suggested: bool,
    /// Whom it suits.
    pub classes: &'static [BmiClass],
    pub days: Vec<Day>,
}

const PROGRAMS: [ProgramKey; 5] =
    [ProgramKey::Gentle, ProgramKey::Start, ProgramKey::Build, ProgramKey::Strength, ProgramKey::Circuit];

fn classes(key: ProgramKey) -> &'static [BmiClass] {
    use BmiClass::{High, Normal, Over, Under};
    match key {
        ProgramKey::Gentle => &[Over, High],
        ProgramKey::Start => &[Under, Normal, Over],
        ProgramKey::Build => &[Under, Normal],
        ProgramKey::Strength => &[Normal, Over],
        ProgramKey::Circuit => &[Normal, Over, High],
    }
}

fn suggested(wishes: &Wishes) -> ProgramKey {
    let is_beginner = wishes.level == Level::Beginner;
    if wishes.age.is_some_and(|age| age >= GENTLE_AGE)
        || wishes.bmi_tenths.is_some_and(|bmi| bmi >= GENTLE_BMI)
    {
        return ProgramKey::Gentle;
    }
    match (wishes.bmi_tenths.map(bmi_class), wishes.goal) {
        (Some(BmiClass::Under), _) => ProgramKey::Build,
        (Some(BmiClass::High), _) if is_beginner => ProgramKey::Gentle,
        (Some(BmiClass::Over), _) if is_beginner => ProgramKey::Start,
        (Some(BmiClass::Over | BmiClass::High), _) => ProgramKey::Circuit,
        (_, Goal::Muscle) => ProgramKey::Build,
        (_, Goal::Strength) if !is_beginner => ProgramKey::Strength,
        (_, Goal::LoseWeight) if !is_beginner => ProgramKey::Circuit,
        _ => ProgramKey::Start,
    }
}

/// A movement. Each has an exercise for a gym, for dumbbells and for the body alone.
type Slot = [&'static str; 3];
const SQUAT: Slot = ["leg-press", "goblet-squat", "bodyweight-squat"];
const HEAVY_SQUAT: Slot = ["back-squat", "goblet-squat", "bodyweight-squat"];
const PUSH: Slot = ["dumbbell-bench-press", "dumbbell-bench-press", "push-up"];
const HEAVY_PUSH: Slot = ["barbell-bench-press", "dumbbell-bench-press", "push-up"];
const PULL: Slot = ["seated-cable-row", "one-arm-dumbbell-row", "back-extension"];
const PULL_DOWN: Slot = ["lat-pulldown", "rear-delt-fly", "back-extension"];
const SHOULDERS: Slot = ["dumbbell-shoulder-press", "dumbbell-shoulder-press", "push-up"];
const HINGE: Slot = ["romanian-deadlift", "romanian-deadlift", "hip-thrust"];
const LUNGE: Slot = ["lunge"; 3];
const HIPS: Slot = ["hip-thrust"; 3];
const CALVES: Slot = ["calf-raise"; 3];
const BICEPS: Slot = ["dumbbell-curl", "dumbbell-curl", "push-up"];
const TRICEPS: Slot = ["triceps-pushdown", "overhead-triceps-extension", "push-up"];
const CRUNCH: Slot = ["crunch"; 3];
const TWIST: Slot = ["russian-twist"; 3];

fn extra(muscle: Muscle) -> Slot {
    match muscle {
        Muscle::Chest => ["chest-fly", "chest-fly", "push-up"],
        Muscle::Back => PULL_DOWN,
        Muscle::Legs => CALVES,
        Muscle::Shoulders => ["lateral-raise", "lateral-raise", "push-up"],
        Muscle::Arms => BICEPS,
        Muscle::Core => CRUNCH,
    }
}

fn slots(key: ProgramKey, kind: DayKind, level: Level) -> Vec<Slot> {
    let is_heavy = matches!(key, ProgramKey::Build | ProgramKey::Strength) && level != Level::Beginner;
    let (squat, push) = if is_heavy { (HEAVY_SQUAT, HEAVY_PUSH) } else { (SQUAT, PUSH) };
    // Lunges need balance and load the knees.
    let single = if key == ProgramKey::Gentle { squat } else { LUNGE };
    match kind {
        DayKind::FullA => vec![squat, push, PULL, HIPS, CRUNCH],
        DayKind::FullB => vec![single, PULL_DOWN, SHOULDERS, HINGE, TWIST],
        DayKind::Upper => vec![push, PULL, SHOULDERS, PULL_DOWN, BICEPS, TRICEPS],
        DayKind::Lower => vec![squat, HINGE, single, HIPS, CALVES, CRUNCH],
    }
}

/// Sets, repetitions and seconds of rest.
fn amount(key: ProgramKey, wishes: &Wishes) -> (u32, u32, u32) {
    let can_load = wishes.level != Level::Beginner && wishes.equipment != Equipment::BodyWeight;
    match key {
        ProgramKey::Gentle => (2, 12, 60),
        ProgramKey::Start => (3, 10, 75),
        ProgramKey::Build if wishes.level == Level::Advanced => (4, 10, 90),
        ProgramKey::Strength if can_load => (4, 6, 150),
        ProgramKey::Build | ProgramKey::Strength => (3, 10, 90),
        ProgramKey::Circuit => (3, 15, 30),
    }
}

fn day(key: ProgramKey, kind: DayKind, weekday: u8, wishes: &Wishes) -> Day {
    let place = match wishes.equipment {
        Equipment::Gym => 0,
        Equipment::Dumbbells => 1,
        Equipment::BodyWeight => 2,
    };
    let mut slots = slots(key, kind, wishes.level);
    // After the first two movements, so that a short workout still has them.
    let is_of_day = |muscle: &&Muscle| match kind {
        DayKind::FullA | DayKind::FullB => true,
        DayKind::Lower => matches!(muscle, Muscle::Legs | Muscle::Core),
        DayKind::Upper => !matches!(muscle, Muscle::Legs | Muscle::Core),
    };
    let wanted: Vec<Slot> =
        wishes.muscles.iter().filter(is_of_day).take(2).map(|muscle| extra(*muscle)).collect();
    slots.splice(2..2, wanted);
    let mut names: Vec<&'static str> = Vec::new();
    for slot in slots {
        if !names.contains(&slot[place]) {
            names.push(slot[place]);
        }
    }
    let (sets, reps, rest_seconds) = amount(key, wishes);
    let times = vec![(sets, rest_seconds); names.len()];
    names.truncate(coach::exercises_that_fit(&times, wishes.minutes));
    let targets = names.into_iter().map(|exercise| Target { exercise, sets, reps, rest_seconds });
    Day { weekday, kind, targets: targets.collect() }
}

fn program(key: ProgramKey, wishes: &Wishes) -> Program {
    // From four days on, two of them follow each other. Then the same muscles should not work on both.
    let is_split = wishes.weekdays.len() >= 4 && wishes.equipment != Equipment::BodyWeight;
    let kinds = if is_split { [DayKind::Upper, DayKind::Lower] } else { [DayKind::FullA, DayKind::FullB] };
    let days = wishes.weekdays.iter().zip(kinds.into_iter().cycle());
    Program {
        key,
        is_suggested: key == suggested(wishes),
        classes: classes(key),
        days: days.map(|(weekday, kind)| day(key, kind, *weekday, wishes)).collect(),
    }
}

/// All of them: the suggested one first, then those that suit the BMI.
#[must_use]
pub fn programs(wishes: &Wishes) -> Vec<Program> {
    let class = wishes.bmi_tenths.map(bmi_class);
    let mut all: Vec<Program> = PROGRAMS.iter().map(|key| program(*key, wishes)).collect();
    all.sort_by_key(|p| (!p.is_suggested, class.is_some_and(|class| !p.classes.contains(&class))));
    all
}

/// Single workouts of the suggested plan, for a day without one. First the one that shares the fewest exercises with
/// `last`, the workout before. Without weights there are too few exercises to split the body.
#[must_use]
pub fn workouts(wishes: &Wishes, last: &[String]) -> (ProgramKey, Vec<Day>) {
    use DayKind::{FullA, FullB, Lower, Upper};
    let key = suggested(wishes);
    let is_split = wishes.weekdays.len() >= 4;
    let kinds: &[DayKind] = match wishes.equipment {
        Equipment::BodyWeight => &[FullA, FullB],
        _ if is_split => &[Upper, Lower, FullA, FullB],
        _ => &[FullA, FullB, Upper, Lower],
    };
    let mut days: Vec<Day> = kinds.iter().map(|kind| day(key, *kind, 1, wishes)).collect();
    let shared =
        |day: &Day| day.targets.iter().filter(|t| last.iter().any(|name| name == t.exercise)).count();
    // Only the two that take turns. The others are for people who want something else.
    days[..2].sort_by_key(shared);
    (key, days)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wishes() -> Wishes {
        Wishes {
            age: None,
            bmi_tenths: None,
            goal: Goal::Fitness,
            level: Level::Beginner,
            equipment: Equipment::Gym,
            minutes: 45,
            weekdays: vec![1, 3, 5],
            muscles: Vec::new(),
        }
    }

    const GOALS: [Goal; 4] = [Goal::Fitness, Goal::Muscle, Goal::Strength, Goal::LoseWeight];
    const LEVELS: [Level; 3] = [Level::Beginner, Level::Intermediate, Level::Advanced];
    const EQUIPMENT: [Equipment; 3] = [Equipment::BodyWeight, Equipment::Dumbbells, Equipment::Gym];

    #[test]
    fn the_bmi_is_rounded_to_tenths() {
        assert_eq!(bmi_tenths(171, 65_500), Some(224));
        assert_eq!(bmi_tenths(170, 53_465), Some(185));
        assert_eq!(bmi_tenths(200, 100_000), Some(250));
        assert_eq!(bmi_tenths(230, 30_000), Some(57));
        assert_eq!(bmi_tenths(120, 300_000), Some(2083));
        assert_eq!(bmi_tenths(0, 65_000), None);
        assert_eq!(bmi_tenths(170, -1_000_000), None);
        assert_eq!(bmi_tenths(170, i64::MAX), None);
    }

    #[test]
    fn classes_begin_at_their_limit() {
        let class = [184, 185, 229, 230, 249, 250].map(bmi_class);
        use BmiClass::{High, Normal, Over, Under};
        assert_eq!(class, [Under, Normal, Normal, Over, Over, High]);
    }

    #[test]
    fn days_can_be_left_out() {
        for days in [&[][..], &[7], &[1, 2, 3, 4, 5, 6]] {
            assert!(check_weekdays(days).is_ok(), "{days:?}");
        }
        for days in [&[0][..], &[8], &[2, 1], &[1, 1], &[1, 2, 3, 4, 5, 6, 7]] {
            assert!(check_weekdays(days).is_err(), "{days:?}");
        }
    }

    #[test]
    fn the_suggestion_follows_the_bmi_first() {
        let suggest = |bmi: Option<u32>, age, level, goal| {
            suggested(&Wishes { bmi_tenths: bmi, age, level, goal, ..wishes() })
        };
        let (new, used) = (Level::Beginner, Level::Intermediate);
        assert_eq!(suggest(None, None, new, Goal::Fitness), ProgramKey::Start);
        assert_eq!(suggest(None, None, new, Goal::Strength), ProgramKey::Start);
        assert_eq!(suggest(None, None, used, Goal::Strength), ProgramKey::Strength);
        assert_eq!(suggest(Some(210), None, used, Goal::LoseWeight), ProgramKey::Circuit);
        assert_eq!(suggest(Some(170), None, used, Goal::LoseWeight), ProgramKey::Build);
        assert_eq!(suggest(Some(240), None, new, Goal::Muscle), ProgramKey::Start);
        assert_eq!(suggest(Some(260), None, new, Goal::Muscle), ProgramKey::Gentle);
        assert_eq!(suggest(Some(260), None, used, Goal::Muscle), ProgramKey::Circuit);
        assert_eq!(suggest(Some(300), None, used, Goal::Muscle), ProgramKey::Gentle);
        assert_eq!(suggest(Some(210), Some(65), used, Goal::Muscle), ProgramKey::Gentle);
        assert_eq!(suggest(Some(210), Some(64), used, Goal::Muscle), ProgramKey::Build);
        for bmi in [150, 200, 240, 260, 350] {
            for (level, goal) in LEVELS.iter().flat_map(|l| GOALS.map(|g| (*l, g))) {
                let key = suggest(Some(bmi), None, level, goal);
                assert!(classes(key).contains(&bmi_class(bmi)), "{bmi} {level:?} {goal:?}");
            }
        }
    }

    #[test]
    fn every_plan_fits_equipment_time_and_days() {
        let muscles =
            [Muscle::Chest, Muscle::Back, Muscle::Legs, Muscle::Shoulders, Muscle::Arms, Muscle::Core];
        for equipment in EQUIPMENT {
            for (level, minutes) in LEVELS.iter().flat_map(|l| [20, 45, 120].map(|m| (*l, m))) {
                for (weekdays, muscle) in [vec![2], vec![1, 3, 5], vec![1, 2, 4, 5, 6, 7]]
                    .iter()
                    .flat_map(|days| muscles.map(|muscle| (days.clone(), muscle)))
                {
                    let wishes =
                        Wishes { equipment, level, minutes, weekdays, muscles: vec![muscle], ..wishes() };
                    let programs = programs(&wishes);
                    assert_eq!(programs.len(), 5);
                    assert!(programs[0].is_suggested);
                    assert_eq!(programs.iter().filter(|p| p.is_suggested).count(), 1);
                    for program in programs {
                        let days: Vec<u8> = program.days.iter().map(|day| day.weekday).collect();
                        assert_eq!(days, wishes.weekdays);
                        for day in program.days {
                            let names: Vec<_> = day.targets.iter().map(|t| t.exercise).collect();
                            assert!((3..=8).contains(&names.len()), "{names:?}");
                            assert!(names.iter().all(|name| coach::fits(name, equipment)), "{names:?}");
                            let mut once = names.clone();
                            once.sort_unstable();
                            once.dedup();
                            assert_eq!(once.len(), names.len(), "{names:?}");
                            for t in &day.targets {
                                let kept = (t.sets, t.reps, t.rest_seconds);
                                let limited =
                                    coach::limit_target(t.sets.into(), t.reps.into(), t.rest_seconds.into());
                                assert_eq!(kept, limited);
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn single_workouts_take_turns() {
        use DayKind::{FullA, FullB, Lower, Upper};
        for equipment in EQUIPMENT {
            for weekdays in [vec![1, 4], vec![1, 2, 4, 5]] {
                for minutes in [20, 45, 120] {
                    let wishes = Wishes { equipment, weekdays: weekdays.clone(), minutes, ..wishes() };
                    let (key, first) = workouts(&wishes, &[]);
                    assert_eq!(key, suggested(&wishes));
                    let kinds: Vec<_> = first.iter().map(|day| day.kind).collect();
                    let expected: &[DayKind] = match (equipment, weekdays.len()) {
                        (Equipment::BodyWeight, _) => &[FullA, FullB],
                        (_, 4) => &[Upper, Lower, FullA, FullB],
                        _ => &[FullA, FullB, Upper, Lower],
                    };
                    assert_eq!(kinds, expected);
                    for day in &first {
                        assert!(day.targets.len() >= 3);
                        assert!(day.targets.iter().all(|t| coach::fits(t.exercise, equipment)));
                    }
                    let names =
                        |day: &Day| day.targets.iter().map(|t| t.exercise.to_owned()).collect::<Vec<_>>();
                    let second = workouts(&wishes, &names(&first[0])).1;
                    assert_eq!(second[0].kind, kinds[1], "{equipment:?} {minutes}");
                    let third = workouts(&wishes, &names(&second[0])).1;
                    assert_eq!(third[0].kind, kinds[0], "{equipment:?} {minutes}");
                }
            }
        }
    }

    #[test]
    fn target_muscles_change_the_plan() {
        let names = |muscles: Vec<Muscle>| -> Vec<&str> {
            let wishes = Wishes { muscles, minutes: 60, ..wishes() };
            programs(&wishes)[0].days[0].targets.iter().map(|t| t.exercise).collect()
        };
        assert!(!names(vec![]).contains(&"dumbbell-curl"));
        assert_eq!(names(vec![Muscle::Arms])[2], "dumbbell-curl");
    }

    #[test]
    fn four_days_are_split_when_there_are_weights() {
        let kinds = |equipment| -> Vec<DayKind> {
            let wishes = Wishes { equipment, weekdays: vec![1, 2, 4, 5], ..wishes() };
            let all = programs(&wishes);
            let kinds = |of: &Program| -> Vec<DayKind> { of.days.iter().map(|day| day.kind).collect() };
            assert!(all.iter().all(|one| kinds(one) == kinds(&all[0])));
            kinds(&all[0])
        };
        use DayKind::{FullA, FullB, Lower, Upper};
        assert_eq!(kinds(Equipment::Gym), [Upper, Lower, Upper, Lower]);
        assert_eq!(kinds(Equipment::BodyWeight), [FullA, FullB, FullA, FullB]);
    }
}
