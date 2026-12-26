//! What a person told about themselves (F25). Stays on the phone, except what the AI coach shows before it is sent.

use fitness_domain::{ValidationError, coach, personal};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{ActivityKind, CoachEquipment, CoachGoal, CoachLevel, CoachTarget, MuscleGroup};

/// The same names on both sides.
macro_rules! same {
    ($($from:ident => $to:ident { $($variant:ident),+ })+) => { $(
        impl From<$from> for personal::$to {
            fn from(value: $from) -> Self {
                match value { $($from::$variant => Self::$variant),+ }
            }
        }
    )+ };
}
macro_rules! shown {
    ($($name:ident { $($variant:ident),+ })+) => { $(
        choice!($name { $($variant),+ });
        impl From<personal::$name> for $name {
            fn from(value: personal::$name) -> Self {
                match value { $(personal::$name::$variant => Self::$variant),+ }
            }
        }
    )+ };
}

same! {
    CoachGoal => Goal { Fitness, Muscle, Strength, LoseWeight }
    CoachLevel => Level { Beginner, Intermediate, Advanced }
    BmiClass => BmiClass { Under, Normal, Over, High }
}
shown! {
    BmiClass { Under, Normal, Over, High }
    ProgramKey { Gentle, Start, Build, Strength, Circuit }
    DayKind { FullA, FullB, Upper, Lower }
}

/// The whole body has no movement of its own.
#[must_use]
pub fn muscle(group: MuscleGroup) -> Option<personal::Muscle> {
    Some(match group {
        MuscleGroup::Chest => personal::Muscle::Chest,
        MuscleGroup::Back => personal::Muscle::Back,
        MuscleGroup::Legs => personal::Muscle::Legs,
        MuscleGroup::Shoulders => personal::Muscle::Shoulders,
        MuscleGroup::Arms => personal::Muscle::Arms,
        MuscleGroup::Core => personal::Muscle::Core,
        MuscleGroup::FullBody => return None,
    })
}

choice!(
    /// In the order of the interface.
    PersonalStep { Goals, Level, Body, Muscles, Activities, Equipment, Schedule, Reminder, Health, Result }
);

choice!(
    /// Only chooses the pictures of the exercises. No plan depends on it.
    Sex { Female, Male }
);

request!(
    /// Everything can be left out. The first goal is the main one. `weekdays`: 1 is Monday, in order.
    /// `reminder_minutes`: before a workout, null for no reminder.
    PersonalProfile {
        sex: Option<Sex>,
        age: Option<u32>,
        height_cm: Option<u32>,
        weight_g: Option<i64>,
        level: Option<CoachLevel>,
        goals: Vec<CoachGoal>,
        muscles: Vec<MuscleGroup>,
        activities: Vec<ActivityKind>,
        equipment: Option<CoachEquipment>,
        minutes: Option<u32>,
        weekdays: Vec<u8>,
        workout_time: Option<String>,
        reminder_minutes: Option<u32>,
    }
);

impl Default for PersonalProfile {
    fn default() -> Self {
        Self {
            sex: None,
            age: None,
            height_cm: None,
            weight_g: None,
            level: None,
            goals: Vec::new(),
            muscles: Vec::new(),
            activities: Vec::new(),
            equipment: None,
            minutes: None,
            weekdays: Vec::new(),
            workout_time: None,
            reminder_minutes: Some(30),
        }
    }
}

fn differ<T: PartialEq>(list: &[T]) -> bool {
    list.iter().enumerate().all(|(place, one)| !list[..place].contains(one))
}

impl PersonalProfile {
    /// The time is checked where it is stored.
    pub fn check(&self) -> Result<(), ValidationError> {
        let wrong = |field, reason| Err(ValidationError { field, reason });
        if self.age.is_some_and(|age| !personal::AGE.contains(&age)) {
            return wrong("age", "outOfRange");
        }
        if self.height_cm.is_some_and(|height| !coach::HEIGHT_CM.contains(&height)) {
            return wrong("heightCm", "outOfRange");
        }
        if self.weight_g.is_some_and(|weight| !coach::WEIGHT_G.contains(&weight)) {
            return wrong("bodyWeightG", "outOfRange");
        }
        if self.minutes.is_some_and(|minutes| !coach::MINUTES.contains(&minutes)) {
            return wrong("minutes", "outOfRange");
        }
        if self.reminder_minutes.is_some_and(|minutes| !personal::REMINDER_MINUTES.contains(&minutes)) {
            return wrong("reminderMinutes", "outOfRange");
        }
        if !differ(&self.goals) || !differ(&self.activities) {
            return wrong("choice", "invalid");
        }
        if !differ(&self.muscles) || self.muscles.contains(&MuscleGroup::FullBody) {
            return wrong("muscles", "invalid");
        }
        personal::check_weekdays(&self.weekdays)
    }
}

request!(PersonalSaveRequest { profile: PersonalProfile, step: PersonalStep, is_finished: bool });

dto!(Bmi { tenths: u32, class: BmiClass });
dto!(
    /// `step` is null until the steps were opened once. `missing`: steps that the AI coach still needs.
    PersonalView {
        profile: PersonalProfile,
        step: Option<PersonalStep>,
        is_finished: bool,
        bmi: Option<Bmi>,
        missing: Vec<PersonalStep>,
    }
);

dto!(ProgramDay { weekday: u8, kind: DayKind, exercises: Vec<CoachTarget> });
dto!(
    /// A ready-made plan. `classes`: whom it suits.
    Program { key: ProgramKey, is_suggested: bool, classes: Vec<BmiClass>, days: Vec<ProgramDay> }
);

impl From<personal::Program> for Program {
    fn from(program: personal::Program) -> Self {
        let days = program.days.into_iter().map(|day| ProgramDay {
            weekday: day.weekday,
            kind: day.kind.into(),
            exercises: day
                .targets
                .into_iter()
                .map(|t| CoachTarget {
                    exercise: t.exercise.to_owned(),
                    sets: t.sets,
                    reps: t.reps,
                    rest_seconds: t.rest_seconds,
                })
                .collect(),
        });
        Self {
            key: program.key.into(),
            is_suggested: program.is_suggested,
            classes: program.classes.iter().map(|class| (*class).into()).collect(),
            days: days.collect(),
        }
    }
}
