//! What the person told about themselves, and ready-made plans (F25). Nothing here is sent anywhere.

use fitness_contracts::{
    Bmi, CoachEquipment, CoachLevel, CoachProfile, PersonalProfile, PersonalSaveRequest, PersonalStep,
    PersonalView, Program, muscle,
};
use fitness_domain::{coach::Equipment, personal};
use serde::{Serialize, de::DeserializeOwned};
use sqlx::SqliteConnection;

use crate::{
    CoreError, Now, Storage, companion,
    text::{choice, read_choice, time},
};

// Used for a plan when the person left them out.
const WEEKDAYS: [u8; 3] = [1, 3, 5];
const MINUTES: u32 = 45;

pub(crate) struct Stored {
    pub profile: PersonalProfile,
    pub birth_year: Option<i32>,
    pub step: Option<PersonalStep>,
    pub is_finished: bool,
}

#[derive(sqlx::FromRow)]
struct Row {
    birth_year: Option<i32>,
    height_cm: Option<u32>,
    weight_g: Option<i64>,
    level: Option<String>,
    goals: String,
    muscles: String,
    activities: String,
    equipment: Option<String>,
    minutes: Option<u32>,
    weekday_mask: u8,
    workout_time: Option<String>,
    reminder_minutes: Option<u32>,
    step: Option<String>,
    is_finished: bool,
    sex: Option<String>,
}

fn list<T: Serialize>(values: &[T]) -> Result<String, CoreError> {
    serde_json::to_string(values).map_err(|_| CoreError::Corrupt("list"))
}

fn read_list<T: DeserializeOwned>(text: &str) -> Result<Vec<T>, CoreError> {
    serde_json::from_str(text).map_err(|_| CoreError::Corrupt("list"))
}

/// The age is the one that is reached in `year`.
pub(crate) async fn stored(
    connection: &mut SqliteConnection,
    year: i32,
) -> Result<Option<Stored>, CoreError> {
    let row: Option<Row> =
        sqlx::query_as("SELECT * FROM personal_profile").fetch_optional(connection).await?;
    let Some(row) = row else { return Ok(None) };
    let age = row.birth_year.and_then(|born| u32::try_from(year.saturating_sub(born)).ok());
    Ok(Some(Stored {
        profile: PersonalProfile {
            sex: row.sex.map(read_choice).transpose()?,
            age: age.map(|age| age.clamp(*personal::AGE.start(), *personal::AGE.end())),
            height_cm: row.height_cm,
            weight_g: row.weight_g,
            level: row.level.map(read_choice).transpose()?,
            goals: read_list(&row.goals)?,
            muscles: read_list(&row.muscles)?,
            activities: read_list(&row.activities)?,
            equipment: row.equipment.map(read_choice).transpose()?,
            minutes: row.minutes,
            weekdays: (1..=7).filter(|day| row.weekday_mask & (1 << (day - 1)) != 0).collect(),
            workout_time: row.workout_time,
            reminder_minutes: row.reminder_minutes,
        },
        birth_year: row.birth_year,
        step: row.step.map(read_choice).transpose()?,
        is_finished: row.is_finished,
    }))
}

pub(crate) async fn profile(
    connection: &mut SqliteConnection,
    now: &Now,
) -> Result<PersonalProfile, CoreError> {
    Ok(stored(connection, now.today().year().into()).await?.map(|s| s.profile).unwrap_or_default())
}

/// The age in the profile is not looked at.
pub(crate) async fn store(
    connection: &mut SqliteConnection,
    now_ms: i64,
    stored: &Stored,
) -> Result<(), CoreError> {
    let profile = &stored.profile;
    let mask = profile.weekdays.iter().fold(0_u8, |mask, day| mask | 1 << (day - 1));
    sqlx::query(
        "INSERT OR REPLACE INTO personal_profile
         VALUES (1, ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)",
    )
    .bind(stored.birth_year)
    .bind(profile.height_cm)
    .bind(profile.weight_g)
    .bind(profile.level.as_ref().map(choice).transpose()?)
    .bind(list(&profile.goals)?)
    .bind(list(&profile.muscles)?)
    .bind(list(&profile.activities)?)
    .bind(profile.equipment.as_ref().map(choice).transpose()?)
    .bind(profile.minutes)
    .bind(mask)
    .bind(&profile.workout_time)
    .bind(profile.reminder_minutes)
    .bind(stored.step.as_ref().map(choice).transpose()?)
    .bind(stored.is_finished)
    .bind(now_ms)
    .bind(profile.sex.as_ref().map(choice).transpose()?)
    .execute(connection)
    .await?;
    Ok(())
}

/// The values for the AI, when none that it needs is missing.
pub(crate) fn for_coach(profile: &PersonalProfile) -> Option<CoachProfile> {
    if !missing(profile).is_empty() {
        return None;
    }
    Some(CoachProfile {
        height_cm: profile.height_cm?,
        weight_g: profile.weight_g?,
        goal: *profile.goals.first()?,
        level: profile.level?,
        equipment: profile.equipment?,
        minutes: profile.minutes?,
        weekdays: profile.weekdays.clone(),
        muscles: (!profile.muscles.is_empty()).then(|| profile.muscles.clone()),
    })
}

fn missing(profile: &PersonalProfile) -> Vec<PersonalStep> {
    [
        (PersonalStep::Goals, profile.goals.is_empty()),
        (PersonalStep::Level, profile.level.is_none()),
        (PersonalStep::Body, profile.height_cm.is_none() || profile.weight_g.is_none()),
        (PersonalStep::Equipment, profile.equipment.is_none() || profile.minutes.is_none()),
        (PersonalStep::Schedule, profile.weekdays.is_empty()),
    ]
    .into_iter()
    .filter_map(|(step, is_missing)| is_missing.then_some(step))
    .collect()
}

/// Days, equipment and minutes of a plan.
pub(crate) fn frame(profile: &PersonalProfile) -> (Vec<u8>, Equipment, u32) {
    let weekdays = if profile.weekdays.is_empty() { WEEKDAYS.to_vec() } else { profile.weekdays.clone() };
    let equipment = profile.equipment.unwrap_or(CoachEquipment::BodyWeight);
    (weekdays, equipment.into(), profile.minutes.unwrap_or(MINUTES))
}

pub(crate) fn bmi(profile: &PersonalProfile) -> Option<u32> {
    personal::bmi_tenths(profile.height_cm?, profile.weight_g?)
}

pub async fn personal_get(storage: &Storage, now: &Now) -> Result<PersonalView, CoreError> {
    let mut connection = storage.reader().acquire().await?;
    let stored = stored(&mut connection, now.today().year().into()).await?;
    let (profile, step, is_finished) = stored.map(|s| (s.profile, s.step, s.is_finished)).unwrap_or_default();
    Ok(PersonalView {
        bmi: bmi(&profile).map(|tenths| Bmi { tenths, class: personal::bmi_class(tenths).into() }),
        missing: missing(&profile),
        profile,
        step,
        is_finished,
    })
}

pub async fn personal_save(
    storage: &Storage,
    now: &Now,
    request: PersonalSaveRequest,
) -> Result<PersonalView, CoreError> {
    let PersonalSaveRequest { profile, step, is_finished } = request;
    profile.check()?;
    if let Some(text) = &profile.workout_time {
        time(text, "localTime")?;
    }
    let year = i32::from(now.today().year());
    let birth_year = profile.age.and_then(|age| Some(year - i32::try_from(age).ok()?));
    let stored = Stored { profile, birth_year, step: Some(step), is_finished };
    let mut tx = storage.writer().begin().await?;
    store(&mut tx, now.wall_ms, &stored).await?;
    companion::keep_class(&mut tx, bmi(&stored.profile)).await?;
    tx.commit().await?;
    personal_get(storage, now).await
}

/// What a plan or a single workout is made for.
pub(crate) fn wishes(profile: &PersonalProfile) -> personal::Wishes {
    let (weekdays, equipment, minutes) = frame(profile);
    personal::Wishes {
        age: profile.age,
        bmi_tenths: bmi(profile),
        goal: profile.goals.first().map_or(personal::Goal::Fitness, |goal| (*goal).into()),
        level: profile.level.unwrap_or(CoachLevel::Beginner).into(),
        equipment,
        minutes,
        weekdays,
        muscles: profile.muscles.iter().filter_map(|group| muscle(*group)).collect(),
    }
}

pub async fn program_list(storage: &Storage, now: &Now) -> Result<Vec<Program>, CoreError> {
    let profile = profile(&mut *storage.reader().acquire().await?, now).await?;
    Ok(personal::programs(&wishes(&profile)).into_iter().map(Program::from).collect())
}
