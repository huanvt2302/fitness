//! The animal that grows with regular training (F26). Stays on the phone.

use fitness_domain::companion;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

macro_rules! species {
    ($($variant:ident),+) => {
        choice!(Species { $($variant),+ });
        impl From<companion::Species> for Species {
            fn from(value: companion::Species) -> Self {
                match value { $(companion::Species::$variant => Self::$variant),+ }
            }
        }
    };
}
species!(Squirrel, Fox, Raccoon, Bear, Wolf, Tiger, Dragon);

dto!(
    /// `stage`: 1 to 3. `level`: where it begins.
    CompanionForm { species: Species, stage: u8, level: u32 }
);
dto!(
    /// `streak`: good weeks in a row. `color`: 0 without one, then 1 to 5, from the weeks in `colors` on.
    /// `path`: all forms in order. `form`: the one of now. `is_new`: it changed since it was looked at.
    Companion {
        level: u32,
        days: u32,
        days_needed: u32,
        streak: u32,
        color: u8,
        colors: Vec<u32>,
        path: Vec<CompanionForm>,
        form: CompanionForm,
        next: Option<CompanionForm>,
        is_new: bool,
    }
);
request!(CompanionSeenRequest { species: Species, stage: u8 });
