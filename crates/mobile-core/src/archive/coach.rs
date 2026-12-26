//! The AI coach in the file: values, plan and reviews. The agreement belongs to one phone, so it is not saved.

use std::collections::HashSet;

use serde_json::json;
use sqlx::SqliteConnection;
use uuid::Uuid;

use super::format::{Archive, CoachDayRow, CoachPlanRow, CoachRow, CoachWeightRow, CoachWorkoutRow};
use crate::{CoreError, coach, text::id};

/// Session, routine, review, and when it was made and used.
type WorkoutParts = (String, Option<String>, Option<String>, Option<i64>, Option<i64>);

/// What this app could not have written is left out, so that it never stops an export.
pub async fn collect(connection: &mut SqliteConnection) -> Result<Option<CoachRow>, CoreError> {
    let plan: Option<(String, String, String, String, String, i64)> = sqlx::query_as(
        "SELECT summary, progression, start_date, end_date, local_time, created_at_ms FROM coach_plan",
    )
    .fetch_optional(&mut *connection)
    .await?;
    let plan = match plan {
        None => None,
        Some((summary, progression, start_date, end_date, local_time, created_at_ms)) => Some(CoachPlanRow {
            summary,
            progression,
            start_date,
            end_date,
            local_time,
            created_at_ms,
            days: days(connection).await?,
        }),
    };
    let rows: Vec<WorkoutParts> = sqlx::query_as(
        "SELECT c.session_id, c.routine_id, c.review, c.reviewed_at_ms, c.applied_at_ms FROM coach_workouts c
         JOIN activity_sessions a ON a.id = c.session_id
         WHERE a.status = 'COMPLETED' ORDER BY a.started_at_ms, a.id",
    )
    .fetch_all(&mut *connection)
    .await?;
    let mut workouts = Vec::with_capacity(rows.len());
    for (session, routine, review, reviewed_at_ms, applied_at_ms) in rows {
        let Ok(session_id) = id(&session) else { continue };
        // A damaged review is left out, but the workout still belongs to its day.
        let review = review.and_then(|text| serde_json::from_str(&text).ok());
        workouts.push(CoachWorkoutRow {
            session_id,
            routine_id: routine.as_deref().and_then(|text| id(text).ok()),
            reviewed_at_ms: reviewed_at_ms.filter(|_| review.is_some()),
            applied_at_ms: applied_at_ms.filter(|_| review.is_some()),
            review,
        });
    }
    let profile = match coach::profile(connection).await {
        Err(CoreError::Corrupt(_)) => None,
        profile => profile?,
    };
    let row = CoachRow { profile, plan, workouts };
    let is_empty = row.profile.is_none() && row.plan.is_none() && row.workouts.is_empty();
    Ok((!is_empty).then_some(row))
}

async fn days(connection: &mut SqliteConnection) -> Result<Vec<CoachDayRow>, CoreError> {
    let rows: Vec<(String, u8, String)> =
        sqlx::query_as("SELECT routine_id, weekday, focus FROM coach_days ORDER BY weekday, routine_id")
            .fetch_all(&mut *connection)
            .await?;
    let weights: Vec<(String, String, i64)> = sqlx::query_as(
        "SELECT routine_id, exercise_id, weight_g FROM coach_weights ORDER BY routine_id, exercise_id",
    )
    .fetch_all(connection)
    .await?;
    let days = rows.into_iter().filter_map(|(routine, weekday, focus)| {
        let own = weights.iter().filter(|(of, ..)| *of == routine);
        let weights = own.filter_map(|(_, exercise, weight_g)| {
            Some(CoachWeightRow { exercise_id: id(exercise).ok()?, weight_g: *weight_g })
        });
        Some(CoachDayRow { routine_id: id(&routine).ok()?, weekday, focus, weights: weights.collect() })
    });
    Ok(days.collect())
}

/// The same without links to records that are not in the file.
pub fn linked(archive: &Archive, built_in: &HashSet<Uuid>) -> Option<CoachRow> {
    let routines: HashSet<Uuid> = archive.routines.iter().map(|r| r.id).collect();
    let exercises: HashSet<Uuid> =
        archive.exercises.iter().map(|e| e.id).chain(built_in.iter().copied()).collect();
    let sessions: HashSet<Uuid> = archive.activities.iter().map(|a| a.id).collect();
    let mut coach = archive.coach.clone()?;
    if let Some(plan) = &mut coach.plan {
        plan.days.retain(|day| routines.contains(&day.routine_id));
        for day in &mut plan.days {
            day.weights.retain(|weight| exercises.contains(&weight.exercise_id));
        }
    }
    coach.workouts.retain(|workout| sessions.contains(&workout.session_id));
    for workout in &mut coach.workouts {
        workout.routine_id = workout.routine_id.filter(|routine| routines.contains(routine));
    }
    Some(coach)
}

/// What the phone has stays: its values, its plan and its reviews.
pub async fn restore(tx: &mut SqliteConnection, row: &CoachRow, now_ms: i64) -> Result<(), CoreError> {
    if let Some(profile) = &row.profile
        && coach::profile(tx).await?.is_none()
    {
        coach::save_profile(tx, now_ms, profile).await?;
    }
    let has_plan: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM coach_plan)").fetch_one(&mut *tx).await?;
    if let Some(plan) = row.plan.as_ref().filter(|_| !has_plan) {
        sqlx::query("INSERT INTO coach_plan VALUES (1, ?1, ?2, ?3, ?4, ?5, ?6)")
            .bind(&plan.summary)
            .bind(&plan.progression)
            .bind(&plan.start_date)
            .bind(&plan.end_date)
            .bind(&plan.local_time)
            .bind(plan.created_at_ms)
            .execute(&mut *tx)
            .await?;
        for day in &plan.days {
            sqlx::query("INSERT INTO coach_days VALUES (?1, ?2, ?3)")
                .bind(day.routine_id.to_string())
                .bind(day.weekday)
                .bind(&day.focus)
                .execute(&mut *tx)
                .await?;
            for weight in &day.weights {
                sqlx::query("INSERT INTO coach_weights VALUES (?1, ?2, ?3)")
                    .bind(day.routine_id.to_string())
                    .bind(weight.exercise_id.to_string())
                    .bind(weight.weight_g)
                    .execute(&mut *tx)
                    .await?;
            }
        }
    }
    for workout in &row.workouts {
        // An imported activity can be known under another ID, and was then not restored.
        sqlx::query(
            "INSERT OR IGNORE INTO coach_workouts SELECT id, ?2, ?3, ?4, ?5 FROM activity_sessions WHERE id = ?1",
        )
        .bind(workout.session_id.to_string())
        .bind(workout.routine_id.map(|id| id.to_string()))
        .bind(workout.review.as_ref().map(|review| json!(review).to_string()))
        .bind(workout.reviewed_at_ms)
        .bind(workout.applied_at_ms)
        .execute(&mut *tx)
        .await?;
    }
    Ok(())
}
