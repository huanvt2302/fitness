//! Texts of commands and of the database: names, dates, times and the names of choices.

use fitness_domain::ValidationError;
use jiff::civil::{Date, Time};
use serde::{Serialize, de::DeserializeOwned};
use uuid::Uuid;

use crate::CoreError;

pub(crate) fn invalid<T>(field: &'static str, reason: &'static str) -> Result<T, CoreError> {
    Err(ValidationError { field, reason }.into())
}

/// The name as the interface knows it, for example `CHEST`.
pub(crate) fn choice(value: &impl Serialize) -> Result<String, CoreError> {
    match serde_json::to_value(value) {
        Ok(serde_json::Value::String(text)) => Ok(text),
        _ => Err(CoreError::Corrupt("choice")),
    }
}

pub(crate) fn read_choice<T: DeserializeOwned>(text: String) -> Result<T, CoreError> {
    serde_json::from_value(serde_json::Value::String(text)).map_err(|_| CoreError::Corrupt("choice"))
}

pub(crate) fn id(text: &str) -> Result<Uuid, CoreError> {
    Uuid::parse_str(text).map_err(|_| CoreError::Corrupt("id"))
}

/// Trimmed, and not empty.
pub(crate) fn name(text: &str, max: usize, field: &'static str) -> Result<String, CoreError> {
    let text = text.trim();
    match text.chars().count() {
        0 => invalid(field, "required"),
        count if count > max => invalid(field, "tooLong"),
        _ => Ok(text.to_owned()),
    }
}

pub(crate) fn number(
    value: u32,
    range: std::ops::RangeInclusive<u32>,
    field: &'static str,
) -> Result<(), CoreError> {
    if range.contains(&value) { Ok(()) } else { invalid(field, "outOfRange") }
}

/// Exactly `YYYY-MM-DD`.
pub(crate) fn date(text: &str, field: &'static str) -> Result<Date, CoreError> {
    match text.parse::<Date>() {
        Ok(date) if date.to_string() == text => Ok(date),
        _ => invalid(field, "invalid"),
    }
}

/// Exactly `HH:MM`.
pub(crate) fn time(text: &str, field: &'static str) -> Result<Time, CoreError> {
    match Time::strptime("%H:%M", text) {
        Ok(time) if clock(time) == text => Ok(time),
        _ => invalid(field, "invalid"),
    }
}

pub(crate) fn clock(time: Time) -> String {
    time.strftime("%H:%M").to_string()
}

pub(crate) fn stored_date(text: &str) -> Result<Date, CoreError> {
    text.parse().map_err(|_| CoreError::Corrupt("date"))
}

pub(crate) fn stored_time(text: &str) -> Result<Time, CoreError> {
    text.parse().map_err(|_| CoreError::Corrupt("time"))
}
