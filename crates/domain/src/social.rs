//! Rules for accounts, people and posts. The phone and the API both call these.

use jiff::civil::Date;

use crate::ValidationError;

/// The terms shown at sign-up. They are a draft until a lawyer has reviewed them.
pub const TERMS_VERSION: &str = "2026-12-draft";
pub const ADULT_AGE: i16 = 18;
pub const MIN_SEARCH_CHARS: usize = 3;
pub const MAX_BIO_CHARS: usize = 300;
pub const MAX_CAPTION_CHARS: usize = 1000;
pub const MAX_COMMENT_CHARS: usize = 500;
pub const MAX_REPORT_CHARS: usize = 1000;
pub const INVITE_CODE_CHARS: usize = 10;
/// No letters or digits that look alike.
pub const INVITE_ALPHABET: &str = "ABCDEFGHJKMNPQRSTUVWXYZ23456789";

type Checked<T> = Result<T, ValidationError>;

/// Lower-cases the name and checks its form: 3 to 30 of `a-z`, `0-9`, `_` and `.`.
pub fn username(input: &str) -> Checked<String> {
    let name = input.trim().to_lowercase();
    let valid = (3..=30).contains(&name.len())
        && name.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_' || c == b'.');
    if valid { Ok(name) } else { Err(ValidationError::new("username", "format")) }
}

/// The beginning of a username to search for.
pub fn search_prefix(input: &str) -> Checked<String> {
    let text = input.trim().trim_start_matches('@').to_lowercase();
    if text.len() < MIN_SEARCH_CHARS {
        return Err(ValidationError::new("query", "tooShort"));
    }
    username(&text).map_err(|_| ValidationError::new("query", "format"))
}

pub fn display_name(input: &str) -> Checked<String> {
    required(input, 50, "displayName")
}

/// Empty text means none.
pub fn bio(input: &str) -> Checked<Option<String>> {
    optional(input, MAX_BIO_CHARS, "bio")
}

pub fn caption(input: &str) -> Checked<Option<String>> {
    optional(input, MAX_CAPTION_CHARS, "caption")
}

pub fn comment(input: &str) -> Checked<String> {
    required(input, MAX_COMMENT_CHARS, "body")
}

pub fn report_details(input: &str) -> Checked<Option<String>> {
    optional(input, MAX_REPORT_CHARS, "details")
}

pub fn group_name(input: &str) -> Checked<String> {
    required(input, 50, "name")
}

/// The title of a challenge or an event.
pub fn item_title(input: &str) -> Checked<String> {
    required(input, 60, "title")
}

pub fn event_place(input: &str) -> Checked<Option<String>> {
    optional(input, 100, "place")
}

pub fn event_note(input: &str) -> Checked<Option<String>> {
    optional(input, 300, "note")
}

/// An event is in the future, at most a year ahead. Five minutes are allowed for a clock that is wrong.
pub fn event_start(starts_at_ms: i64, now_ms: i64) -> Checked<()> {
    const MINUTE: i64 = 60_000;
    let ahead = starts_at_ms.saturating_sub(now_ms);
    let allowed = (-5 * MINUTE..=365 * 24 * 60 * MINUTE).contains(&ahead);
    if allowed { Ok(()) } else { Err(ValidationError::new("startsAt", "outOfRange")) }
}

/// Removes spaces and dashes that people add when typing a code.
pub fn invite_code(input: &str) -> Checked<String> {
    let code: String =
        input.chars().filter(|c| !c.is_whitespace() && *c != '-').collect::<String>().to_uppercase();
    let valid =
        code.chars().count() == INVITE_CODE_CHARS && code.chars().all(|c| INVITE_ALPHABET.contains(c));
    if valid { Ok(code) } else { Err(ValidationError::new("code", "format")) }
}

/// The beta is for adults. Someone born on 29 February becomes an adult on 1 March.
pub fn confirm_adult(birth_date: &str, today: Date) -> Checked<()> {
    let invalid = ValidationError::new("birthDate", "format");
    let born: Date = birth_date.parse().map_err(|_| invalid.clone())?;
    if born > today || born.year() < today.year() - 120 {
        return Err(invalid);
    }
    let had_birthday = (today.month(), today.day()) >= (born.month(), born.day());
    let age = today.year() - born.year() - i16::from(!had_birthday);
    if age >= ADULT_AGE { Ok(()) } else { Err(ValidationError::new("birthDate", "tooYoung")) }
}

fn required(input: &str, max: usize, field: &'static str) -> Checked<String> {
    optional(input, max, field)?.ok_or(ValidationError::new(field, "required"))
}

fn optional(input: &str, max: usize, field: &'static str) -> Checked<Option<String>> {
    let text = input.trim();
    if text.chars().count() > max {
        return Err(ValidationError::new(field, "tooLong"));
    }
    if text.chars().any(|c| c.is_control() && c != '\n') {
        return Err(ValidationError::new(field, "format"));
    }
    Ok((!text.is_empty()).then(|| text.to_owned()))
}
