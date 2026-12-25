//! Can this phone record a run now, and what may go wrong?

use serde::Deserialize;

/// What Android reports.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(clippy::struct_excessive_bools)]
pub struct PhoneFacts {
    pub has_gps: bool,
    pub precise: bool,
    pub approximate: bool,
    pub location_on: bool,
    pub notifications_on: bool,
    /// `PowerManager.LOCATION_MODE_*`.
    pub location_power_save_mode: i32,
    pub background_restricted: bool,
    pub manufacturer: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Problem {
    NoGps,
    LocationOff,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Warning {
    ScreenOffStopsGps,
    BackgroundRestricted,
    NotificationsOff,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Maker {
    Samsung,
    Xiaomi,
    Oppo,
    Vivo,
    Huawei,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Readiness {
    pub problem: Option<Problem>,
    pub asks_permission: bool,
    pub warnings: Vec<Warning>,
    pub maker: Maker,
}

#[must_use]
pub fn check(facts: &PhoneFacts) -> Readiness {
    let problem = if !facts.has_gps {
        Some(Problem::NoGps)
    } else if facts.location_on {
        None
    } else {
        Some(Problem::LocationOff)
    };
    // GPS off, all off, or requests held back while the screen is off.
    let screen_off = matches!(facts.location_power_save_mode, 1 | 2 | 4);
    let warnings = [
        (screen_off, Warning::ScreenOffStopsGps),
        (facts.background_restricted, Warning::BackgroundRestricted),
        (!facts.notifications_on, Warning::NotificationsOff),
    ];
    Readiness {
        problem,
        asks_permission: !facts.precise,
        warnings: warnings.into_iter().filter_map(|(applies, warning)| applies.then_some(warning)).collect(),
        maker: maker(&facts.manufacturer),
    }
}

fn maker(manufacturer: &str) -> Maker {
    match manufacturer.trim().to_lowercase().as_str() {
        "samsung" => Maker::Samsung,
        "xiaomi" | "redmi" | "poco" => Maker::Xiaomi,
        "oppo" | "realme" | "oneplus" => Maker::Oppo,
        "vivo" => Maker::Vivo,
        "huawei" | "honor" => Maker::Huawei,
        _ => Maker::Other,
    }
}
