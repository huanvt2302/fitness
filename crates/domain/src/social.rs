//! Rules for accounts, people and posts. The phone and the API both call these.

use jiff::civil::Date;

use crate::ValidationError;

/// The terms shown at sign-up. They are a draft until a lawyer has reviewed them.
pub const TERMS_VERSION: &str = "2026-12-draft";
pub const ADULT_AGE: i16 = 18;
pub const MIN_PASSWORD_CHARS: usize = 10;
/// The sign-in service cannot use more than 72 bytes.
pub const MAX_PASSWORD_BYTES: usize = 72;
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

/// A basic check. Only the verification code proves that an address works.
pub fn email(input: &str) -> Checked<String> {
    let email = input.trim();
    let valid = email.len() <= 254
        && !email.chars().any(|c| c.is_whitespace() || c.is_control())
        && email.split_once('@').is_some_and(|(name, domain)| {
            !name.is_empty()
                && !domain.contains('@')
                && domain.split('.').count() > 1
                && domain.split('.').all(|part| !part.is_empty())
        });
    if valid { Ok(email.to_lowercase()) } else { Err(ValidationError::new("email", "format")) }
}

pub fn new_password(input: &str) -> Checked<()> {
    if input.chars().count() < MIN_PASSWORD_CHARS {
        return Err(ValidationError::new("password", "tooShort"));
    }
    if input.len() > MAX_PASSWORD_BYTES {
        return Err(ValidationError::new("password", "tooLong"));
    }
    Ok(())
}

pub fn email_code(input: &str) -> Checked<String> {
    let code: String = input.chars().filter(|c| !c.is_whitespace()).collect();
    let valid = (6..=10).contains(&code.len()) && code.bytes().all(|c| c.is_ascii_digit());
    if valid { Ok(code) } else { Err(ValidationError::new("code", "format")) }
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
