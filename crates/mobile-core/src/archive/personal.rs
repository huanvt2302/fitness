//! What the person told about themselves, in the file.

use fitness_contracts::PersonalProfile;
use sqlx::SqliteConnection;

use super::format::{Archive, PersonalRow};
use crate::{
    CoreError,
    personal::{self, Stored},
};

/// The age belongs to a year, so the file has the year of birth instead.
fn without_age(profile: PersonalProfile) -> PersonalProfile {
    PersonalProfile { age: None, ..profile }
}

/// What this app could not have written is left out, so that it never stops an export.
pub async fn collect(connection: &mut SqliteConnection) -> Result<Option<PersonalRow>, CoreError> {
    let stored = match personal::stored(connection, 0).await {
        Err(CoreError::Corrupt(_)) => None,
        stored => stored?,
    };
    Ok(stored.map(|Stored { profile, birth_year, step, is_finished }| PersonalRow {
        birth_year,
        profile: without_age(profile),
        step,
        is_finished,
    }))
}

/// A file of 0.8 has these values with the coach. What the phone has stays, unless nothing was entered there.
pub async fn restore(tx: &mut SqliteConnection, archive: &Archive, now_ms: i64) -> Result<(), CoreError> {
    let old = archive.coach.as_ref().and_then(|coach| coach.profile.clone());
    let wanted = match (&archive.personal, old) {
        (Some(row), _) => Stored {
            profile: row.profile.clone(),
            birth_year: row.birth_year,
            step: row.step,
            is_finished: row.is_finished,
        },
        (None, Some(old)) => Stored {
            profile: PersonalProfile {
                height_cm: Some(old.height_cm),
                weight_g: Some(old.weight_g),
                level: Some(old.level),
                goals: vec![old.goal],
                equipment: Some(old.equipment),
                minutes: Some(old.minutes),
                weekdays: old.weekdays,
                ..PersonalProfile::default()
            },
            birth_year: None,
            step: None,
            is_finished: false,
        },
        (None, None) => return Ok(()),
    };
    let present = personal::stored(tx, 0).await?;
    let is_free = present
        .is_none_or(|now| now.birth_year.is_none() && without_age(now.profile) == PersonalProfile::default());
    if is_free {
        personal::store(tx, now_ms, &wanted).await?;
    }
    Ok(())
}
