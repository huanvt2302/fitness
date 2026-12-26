//! The animal that grows with regular training (F26). Nothing here is sent anywhere.

use fitness_contracts::{BmiClass, Companion, CompanionForm, CompanionSeenRequest, Species};
use fitness_domain::{companion, personal::bmi_class};
use sqlx::SqliteConnection;

use crate::{
    CoreError, Now, Storage, personal,
    text::{choice, read_choice, stored_date},
};

type Class = fitness_domain::personal::BmiClass;

async fn class(connection: &mut SqliteConnection, bmi: Option<u32>) -> Result<Option<Class>, CoreError> {
    let kept: Option<Option<String>> =
        sqlx::query_scalar("SELECT bmi_class FROM companion").fetch_optional(connection).await?;
    let kept = kept.flatten().map(read_choice::<BmiClass>).transpose()?;
    Ok(companion::kept_class(kept.map(Into::into), bmi.map(bmi_class)))
}

/// After the height or weight was saved.
pub(crate) async fn keep_class(connection: &mut SqliteConnection, bmi: Option<u32>) -> Result<(), CoreError> {
    let class = class(connection, bmi).await?.map(|class| choice(&BmiClass::from(class))).transpose()?;
    sqlx::query(
        "INSERT INTO companion (id, bmi_class) VALUES (1, ?1)
         ON CONFLICT (id) DO UPDATE SET bmi_class = excluded.bmi_class",
    )
    .bind(class)
    .execute(connection)
    .await?;
    Ok(())
}

pub async fn companion_get(storage: &Storage, now: &Now) -> Result<Companion, CoreError> {
    let mut tx = storage.reader().begin().await?;
    let profile = personal::profile(&mut tx, now).await?;
    let class = class(&mut tx, personal::bmi(&profile)).await?;
    let dates: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT local_date FROM activity_sessions WHERE status = 'COMPLETED' AND superseded_by IS NULL",
    )
    .fetch_all(&mut *tx)
    .await?;
    let dates = dates.iter().map(|date| stored_date(date)).collect::<Result<Vec<_>, _>>()?;
    let weeks = companion::weeks(dates, now.today());
    let level = companion::level(weeks.good);
    let path: Vec<CompanionForm> = companion::path(class)
        .into_iter()
        .map(|form| CompanionForm { species: form.species.into(), stage: form.stage, level: form.level })
        .collect();
    let current = path.iter().rposition(|form| form.level <= level).unwrap_or(0);
    let form = path.get(current).cloned().ok_or(CoreError::Corrupt("path"))?;

    let seen: Option<(Option<String>, Option<u8>)> =
        sqlx::query_as("SELECT seen_species, seen_stage FROM companion").fetch_optional(&mut *tx).await?;
    let is_new = match seen {
        Some((Some(species), Some(stage))) => {
            let species: Species = read_choice(species)?;
            // An animal that is not on the way belongs to an earlier range of the BMI.
            path.iter()
                .position(|form| (form.species, form.stage) == (species, stage))
                .is_none_or(|place| place < current)
        }
        _ => current > 0,
    };
    Ok(Companion {
        level,
        days: weeks.days,
        days_needed: companion::DAYS,
        streak: weeks.streak,
        color: companion::color(weeks.streak),
        colors: companion::COLORS.to_vec(),
        form,
        next: path.get(current + 1).cloned(),
        path,
        is_new,
    })
}

pub async fn companion_seen(
    storage: &Storage,
    now: &Now,
    request: CompanionSeenRequest,
) -> Result<Companion, CoreError> {
    let CompanionSeenRequest { species, stage } = request;
    if !(1..=3).contains(&stage) {
        return Err(fitness_domain::ValidationError { field: "choice", reason: "invalid" }.into());
    }
    sqlx::query(
        "INSERT INTO companion (id, seen_species, seen_stage) VALUES (1, ?1, ?2)
         ON CONFLICT (id) DO UPDATE SET seen_species = excluded.seen_species, seen_stage = excluded.seen_stage",
    )
    .bind(choice(&species)?)
    .bind(stage)
    .execute(storage.writer())
    .await?;
    companion_get(storage, now).await
}
