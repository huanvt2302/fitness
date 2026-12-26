//! A gym workout that was written down afterwards (F32): when it was, and if wanted muscle groups, a note and one
//! photo. The photo stays in this database and is never uploaded.

use fitness_contracts::{ActivityDetail, MuscleGroup, QuickLog, QuickLogRequest, SessionType, WorkoutPhoto};
use fitness_domain::{Activity, ActivityType, DataSource, NewActivity, guided::check_quick_log};
use sqlx::SqliteConnection;
use uuid::Uuid;

use crate::{
    CoreError, MobileCore, Now, Storage,
    activities::detail,
    files, gym, jpeg,
    overlap::resolve,
    plans,
    storage::{complete_activity, find_activity, insert_activity},
    text::{choice, id, invalid, read_choice},
};

/// A prepared picture and its size.
type Photo = (Vec<u8>, i32, i32);

pub(crate) async fn quick_log(
    connection: &mut SqliteConnection,
    session: Uuid,
) -> Result<Option<QuickLog>, CoreError> {
    if gym::session_type(connection, session).await? != Some(SessionType::QuickLog) {
        return Ok(None);
    }
    let names: Vec<String> =
        sqlx::query_scalar("SELECT muscle_group FROM session_muscles WHERE session_id = ?1")
            .bind(session.to_string())
            .fetch_all(&mut *connection)
            .await?;
    let mut muscles = names.into_iter().map(read_choice).collect::<Result<Vec<MuscleGroup>, _>>()?;
    muscles.sort_by_key(|group| *group as u8);
    let photo: Option<(String, u32, u32)> =
        sqlx::query_as("SELECT id, width, height FROM workout_photos WHERE session_id = ?1")
            .bind(session.to_string())
            .fetch_optional(connection)
            .await?;
    let photo =
        photo.map(|(key, width, height)| Ok::<_, CoreError>(WorkoutPhoto { id: id(&key)?, width, height }));
    Ok(Some(QuickLog { muscles, photo: photo.transpose()? }))
}

/// The JPEG for the interface.
pub(crate) async fn photo(storage: &Storage, photo: Uuid) -> Result<Vec<u8>, CoreError> {
    jpeg(&mut *storage.reader().acquire().await?, photo).await
}

pub(crate) async fn jpeg(connection: &mut SqliteConnection, photo: Uuid) -> Result<Vec<u8>, CoreError> {
    let bytes: Option<Vec<u8>> = sqlx::query_scalar("SELECT jpeg FROM workout_photos WHERE id = ?1")
        .bind(photo.to_string())
        .fetch_optional(connection)
        .await?;
    bytes.ok_or(CoreError::NotFound)
}

async fn save(
    storage: &Storage,
    now: &Now,
    request: QuickLogRequest,
    photo: Option<Photo>,
) -> Result<ActivityDetail, CoreError> {
    let mut tx = storage.writer().begin().await?;
    let old = match request.id {
        Some(id) => {
            let old = find_activity(&mut tx, id).await?;
            if old.session_type != Some(SessionType::QuickLog) {
                return Err(CoreError::NotFound);
            }
            Some(old)
        }
        None => None,
    };
    let title = match (&old, &request.occurrence) {
        (Some(old), _) => old.title.clone(),
        (None, Some(at)) => Some(plans::link(&mut tx, now, at).await?),
        (None, None) => None,
    };
    let data = NewActivity {
        activity_type: ActivityType::Gym,
        source: DataSource::Manual,
        title,
        started_at_ms: request.started_at_ms,
        ended_at_ms: request.ended_at_ms,
        utc_offset_minutes: request.utc_offset_minutes,
        active_ms: request.ended_at_ms.saturating_sub(request.started_at_ms),
        distance_m: None,
        avg_heart_rate_bpm: None,
        notes: request.notes,
    };
    check_quick_log(&data, now.wall_ms)?;
    let activity = Activity::new(request.id.unwrap_or_else(Uuid::now_v7), data)?;
    let key = activity.id.to_string();
    if old.is_some() {
        complete_activity(&mut tx, &activity, now.wall_ms).await?;
    } else {
        insert_activity(&mut tx, &activity, now.wall_ms).await?;
        let at = request.occurrence.as_ref();
        sqlx::query(
            "UPDATE activity_sessions SET session_type = ?2, schedule_id = ?3, occurrence_date = ?4 WHERE id = ?1",
        )
        .bind(&key)
        .bind(choice(&SessionType::QuickLog)?)
        .bind(at.map(|at| at.schedule_id.to_string()))
        .bind(at.map(|at| &at.original_date))
        .execute(&mut *tx)
        .await?;
    }
    sqlx::query("DELETE FROM session_muscles WHERE session_id = ?1").bind(&key).execute(&mut *tx).await?;
    for group in &request.muscles {
        sqlx::query("INSERT OR IGNORE INTO session_muscles (session_id, muscle_group) VALUES (?1, ?2)")
            .bind(&key)
            .bind(choice(group)?)
            .execute(&mut *tx)
            .await?;
    }
    if photo.is_some() || request.remove_photo {
        sqlx::query("DELETE FROM workout_photos WHERE session_id = ?1").bind(&key).execute(&mut *tx).await?;
    }
    if let Some((bytes, width, height)) = photo {
        // A new ID for each photo, so the interface never shows an earlier one.
        sqlx::query(
            "INSERT INTO workout_photos (session_id, id, width, height, jpeg) VALUES (?1, ?2, ?3, ?4, ?5)",
        )
        .bind(&key)
        .bind(Uuid::now_v7().to_string())
        .bind(width)
        .bind(height)
        .bind(bytes)
        .execute(&mut *tx)
        .await?;
    }
    resolve(&mut tx, activity.id).await?;
    let detail = detail(&mut tx, now, activity.id).await?;
    tx.commit().await?;
    Ok(detail)
}

impl MobileCore {
    pub async fn quick_log_save(
        &self,
        now: &Now,
        request: QuickLogRequest,
    ) -> Result<ActivityDetail, CoreError> {
        let account = self.signed_in().await?;
        let draft = request.photo_draft_id.map(|draft| account.draft_file(draft));
        let photo = match &draft {
            Some(file) => {
                let bytes = files::read(file)?.ok_or(CoreError::NotFound)?;
                let Some((width, height)) = jpeg::plain_size(&bytes) else {
                    return invalid("file", "notAnImage");
                };
                Some((bytes, width, height))
            }
            None => None,
        };
        let is_exchanged = request.id.is_some() && (photo.is_some() || request.remove_photo);
        let detail = save(&account.storage, now, request, photo).await?;
        if let Some(file) = &draft {
            self.log("delete a used draft", files::remove(file));
        }
        if is_exchanged {
            account.storage.empty_journal().await;
        }
        Ok(detail)
    }
}
