//! The AI coach (F22). Asks the FitnessCircle server, never a provider, and only after the person agreed. The server
//! has corrected every answer, and this module does it once more. Nothing changes a plan without a tap.

use std::sync::Arc;

use fitness_contracts::{
    ActivityKind, AiModel, AiModelsRequest, AiSettings, AiSettingsRequest, AiStatus, AiTest,
    CoachAgreeRequest, CoachAgreement, CoachAskPlanRequest, CoachAskReviewRequest, CoachDone, CoachDraft,
    CoachLanguage, CoachPlan, CoachPlanBody, CoachPlanDay, CoachProfile, CoachReview, CoachReviewBody,
    CoachSavePlanRequest, CoachSet, CoachView, CoachWeight, CoachWorkout, CoachWorkoutRequest,
    CoachWorkoutReview, Exercise, GymSet, OccurrenceStatus, RoutineExercise, RoutineSaveRequest,
    ScheduleSaveRequest,
};
use jiff::{ToSpan, civil::Date};
use reqwest::Method;
use sqlx::SqliteConnection;
use uuid::Uuid;

use crate::{
    Account, CoreError, MobileCore, Now, Storage,
    api::Call,
    gym, plans,
    text::{choice, clock, date, id, invalid, read_choice, stored_date, time},
};

/// "The last 28 days" of the screen and of a review.
const DAYS: i32 = 28;
const SHOWN_WORKOUTS: u32 = 5;
const REMINDER_MINUTES: u32 = 30;
const START_WITHIN_DAYS: i32 = 365;
const MAX_MINUTES: i64 = 48 * 60;

// What is stored

async fn agreement(connection: &mut SqliteConnection) -> Result<Option<CoachAgreement>, CoreError> {
    let row: Option<(String, bool)> = sqlx::query_as("SELECT service, after_each_workout FROM coach_consent")
        .fetch_optional(connection)
        .await?;
    Ok(row.map(|(service, after_each_workout)| CoachAgreement { service, after_each_workout }))
}

async fn agreed_service(connection: &mut SqliteConnection) -> Result<String, CoreError> {
    let agreement = agreement(connection).await?;
    Ok(agreement.ok_or(CoreError::ConflictIn("coach", "notAgreed"))?.service)
}

#[derive(sqlx::FromRow)]
struct ProfileRow {
    height_cm: u32,
    weight_g: i64,
    goal: String,
    level: String,
    equipment: String,
    minutes: u32,
    weekday_mask: u8,
}

pub(crate) async fn profile(connection: &mut SqliteConnection) -> Result<Option<CoachProfile>, CoreError> {
    let row: Option<ProfileRow> = sqlx::query_as(
        "SELECT height_cm, weight_g, goal, level, equipment, minutes, weekday_mask FROM coach_profile",
    )
    .fetch_optional(connection)
    .await?;
    row.map(|row| {
        Ok(CoachProfile {
            height_cm: row.height_cm,
            weight_g: row.weight_g,
            goal: read_choice(row.goal)?,
            level: read_choice(row.level)?,
            equipment: read_choice(row.equipment)?,
            minutes: row.minutes,
            weekdays: (1..=7).filter(|day| row.weekday_mask & (1 << (day - 1)) != 0).collect(),
        })
    })
    .transpose()
}

pub(crate) async fn save_profile(
    connection: &mut SqliteConnection,
    now_ms: i64,
    profile: &CoachProfile,
) -> Result<(), CoreError> {
    let mask = profile.weekdays.iter().fold(0_u8, |mask, day| mask | 1 << (day - 1));
    sqlx::query("INSERT OR REPLACE INTO coach_profile VALUES (1, ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)")
        .bind(profile.height_cm)
        .bind(profile.weight_g)
        .bind(choice(&profile.goal)?)
        .bind(choice(&profile.level)?)
        .bind(choice(&profile.equipment)?)
        .bind(profile.minutes)
        .bind(mask)
        .bind(now_ms)
        .execute(connection)
        .await?;
    Ok(())
}

async fn weights(connection: &mut SqliteConnection, routine: Uuid) -> Result<Vec<CoachWeight>, CoreError> {
    let rows: Vec<(String, i64)> =
        sqlx::query_as("SELECT exercise_id, weight_g FROM coach_weights WHERE routine_id = ?1")
            .bind(routine.to_string())
            .fetch_all(connection)
            .await?;
    rows.into_iter()
        .map(|(exercise, weight_g)| Ok(CoachWeight { exercise_id: id(&exercise)?, weight_g }))
        .collect()
}

/// Without days whose routine the person has archived.
async fn plan(connection: &mut SqliteConnection) -> Result<Option<CoachPlan>, CoreError> {
    let row: Option<(String, String, String, String, String)> =
        sqlx::query_as("SELECT summary, progression, start_date, end_date, local_time FROM coach_plan")
            .fetch_optional(&mut *connection)
            .await?;
    let Some((summary, progression, start_date, end_date, local_time)) = row else { return Ok(None) };
    let rows: Vec<(String, u8, String)> = sqlx::query_as(
        "SELECT d.routine_id, d.weekday, d.focus FROM coach_days d JOIN gym_routines r ON r.id = d.routine_id
         WHERE r.archived_at_ms IS NULL ORDER BY d.weekday",
    )
    .fetch_all(&mut *connection)
    .await?;
    let mut days = Vec::with_capacity(rows.len());
    for (routine, weekday, focus) in rows {
        let routine = id(&routine)?;
        let weights = weights(connection, routine).await?;
        days.push(CoachPlanDay {
            weekday,
            focus,
            routine: gym::routine(connection, routine).await?,
            weights,
        });
    }
    Ok(Some(CoachPlan { summary, progression, start_date, end_date, local_time, days }))
}

/// Planned and done gym workouts in the 28 days up to `end`. A workout of today counts as planned once it is done.
async fn kept_up(connection: &mut SqliteConnection, now: &Now, end: Date) -> Result<(u32, u32), CoreError> {
    let start = end.saturating_sub((DAYS - 1).days());
    let board = plans::Board::load(connection, now).await?;
    let (mut planned, mut done) = (0, 0);
    for day in start.series(1.day()).take_while(|day| *day <= end) {
        for workout in board.day(day).workouts.iter().filter(|w| w.activity_type == ActivityKind::Gym) {
            planned += u32::from(!matches!(
                workout.status,
                OccurrenceStatus::Rest | OccurrenceStatus::Planned | OccurrenceStatus::InProgress
            ));
            // Marked by hand. Those with a record are counted below.
            done += u32::from(workout.status == OccurrenceStatus::Done && workout.session_id.is_none());
        }
    }
    let recorded: u32 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM activity_sessions WHERE status = 'COMPLETED' AND activity_type = 'GYM'
           AND source <> 'HEALTH_CONNECT' AND superseded_by IS NULL AND local_date BETWEEN ?1 AND ?2",
    )
    .bind(start.to_string())
    .bind(end.to_string())
    .fetch_one(connection)
    .await?;
    Ok((planned.min(300), (done + recorded).min(300)))
}

async fn view(connection: &mut SqliteConnection, now: &Now) -> Result<CoachView, CoreError> {
    let (planned, done) = kept_up(connection, now, now.today()).await?;
    let rows: Vec<(String, Option<String>, String, bool)> = sqlx::query_as(
        "SELECT a.id, a.title, a.local_date, c.review IS NOT NULL FROM activity_sessions a
         LEFT JOIN coach_workouts c ON c.session_id = a.id
         WHERE a.status = 'COMPLETED' AND a.source = 'GYM'
         ORDER BY a.started_at_ms DESC, a.id DESC LIMIT ?1",
    )
    .bind(SHOWN_WORKOUTS)
    .fetch_all(&mut *connection)
    .await?;
    let workouts = rows
        .into_iter()
        .map(|(session, title, date, is_reviewed)| {
            Ok(CoachWorkout { session_id: id(&session)?, title, date, is_reviewed })
        })
        .collect::<Result<_, CoreError>>()?;
    Ok(CoachView {
        agreement: agreement(connection).await?,
        profile: profile(connection).await?,
        plan: plan(connection).await?,
        planned,
        done,
        workouts,
    })
}

pub async fn coach_get(storage: &Storage, now: &Now) -> Result<CoachView, CoreError> {
    view(&mut *storage.reader().acquire().await?, now).await
}

pub async fn coach_agree(
    storage: &Storage,
    now: &Now,
    request: CoachAgreeRequest,
) -> Result<CoachView, CoreError> {
    sqlx::query("INSERT OR REPLACE INTO coach_consent VALUES (1, ?1, ?2, ?3)")
        .bind(&request.service)
        .bind(request.after_each_workout)
        .bind(now.wall_ms)
        .execute(storage.writer())
        .await?;
    coach_get(storage, now).await
}

pub async fn coach_withdraw(storage: &Storage, now: &Now) -> Result<CoachView, CoreError> {
    sqlx::query("DELETE FROM coach_consent").execute(storage.writer()).await?;
    coach_get(storage, now).await
}

// The plan

/// What was done stays. The routines are archived, because the history of a workout does not need them.
async fn end_plan(tx: &mut SqliteConnection, now: &Now) -> Result<(), CoreError> {
    let routines: Vec<String> = sqlx::query_scalar(
        "SELECT d.routine_id FROM coach_days d JOIN gym_routines r ON r.id = d.routine_id
         WHERE r.archived_at_ms IS NULL",
    )
    .fetch_all(&mut *tx)
    .await?;
    for routine in routines {
        // Also a schedule that the person has changed since.
        plans::end_of_routine(tx, now, id(&routine)?).await?;
        gym::archive_routine(tx, now, id(&routine)?).await?;
    }
    for sql in ["DELETE FROM coach_days", "DELETE FROM coach_plan"] {
        sqlx::query(sql).execute(&mut *tx).await?;
    }
    Ok(())
}

pub async fn coach_end_plan(storage: &Storage, now: &Now) -> Result<CoachView, CoreError> {
    let mut tx = storage.writer().begin().await?;
    end_plan(&mut tx, now).await?;
    let view = view(&mut tx, now).await?;
    tx.commit().await?;
    Ok(view)
}

pub async fn coach_save_plan(
    storage: &Storage,
    now: &Now,
    request: CoachSavePlanRequest,
) -> Result<CoachView, CoreError> {
    let start = date(&request.start_date, "startDate")?;
    let local_time = clock(time(&request.local_time, "localTime")?);
    let today = now.today();
    if start < today || start > today.saturating_add(START_WITHIN_DAYS.days()) {
        return invalid("startDate", "outOfRange");
    }
    let weeks = match request.weeks {
        4 => 4,
        8 => 8,
        12 => 12,
        _ => return invalid("weeks", "invalid"),
    };
    let end = start.saturating_add((weeks * 7 - 1).days());
    let mut tx = storage.writer().begin().await?;
    let profile = profile(&mut tx).await?;
    let Some((profile, draft)) = profile.and_then(|p| request.draft.tidy(&p).map(|draft| (p, draft))) else {
        return invalid("draft", "invalid");
    };
    end_plan(&mut tx, now).await?;
    sqlx::query("INSERT INTO coach_plan VALUES (1, ?1, ?2, ?3, ?4, ?5, ?6)")
        .bind(&draft.summary)
        .bind(&draft.progression)
        .bind(start.to_string())
        .bind(end.to_string())
        .bind(&local_time)
        .bind(now.wall_ms)
        .execute(&mut *tx)
        .await?;
    for day in &draft.days {
        let mut exercises = Vec::with_capacity(day.exercises.len());
        for target in &day.exercises {
            exercises.push(RoutineExercise {
                exercise_id: gym::built_in(&mut tx, &target.exercise).await?,
                target_sets: Some(target.sets),
                target_reps: Some(target.reps),
                rest_seconds: Some(target.rest_seconds),
            });
        }
        let routine = RoutineSaveRequest { id: None, name: day.name.clone(), exercises };
        let routine = gym::save_routine(&mut tx, now, routine).await?.id;
        let schedule = ScheduleSaveRequest {
            id: None,
            title: day.name.clone(),
            activity_type: ActivityKind::Gym,
            routine_id: Some(routine),
            is_rest_day: false,
            start_date: start.to_string(),
            end_date: Some(end.to_string()),
            local_time: local_time.clone(),
            weekdays: vec![day.weekday],
            planned_minutes: Some(profile.minutes),
            reminder_minutes_before: Some(REMINDER_MINUTES),
        };
        plans::save_schedule(&mut tx, now, schedule).await?;
        sqlx::query("INSERT INTO coach_days VALUES (?1, ?2, ?3)")
            .bind(routine.to_string())
            .bind(day.weekday)
            .bind(&day.focus)
            .execute(&mut *tx)
            .await?;
    }
    let view = view(&mut tx, now).await?;
    tx.commit().await?;
    Ok(view)
}

// Each workout

/// Remembers that a workout belongs to the plan.
pub(crate) async fn workout_started(
    tx: &mut SqliteConnection,
    session: Uuid,
    routine: Uuid,
) -> Result<(), CoreError> {
    sqlx::query(
        "INSERT INTO coach_workouts (session_id, routine_id) SELECT ?1, routine_id FROM coach_days WHERE routine_id = ?2",
    )
    .bind(session.to_string())
    .bind(routine.to_string())
    .execute(tx)
    .await?;
    Ok(())
}

/// From now on what was really lifted is the better suggestion, until the next review.
pub(crate) async fn workout_finished(tx: &mut SqliteConnection, session: Uuid) -> Result<(), CoreError> {
    sqlx::query(
        "DELETE FROM coach_weights WHERE routine_id = (SELECT routine_id FROM coach_workouts WHERE session_id = ?1)
           AND exercise_id IN (SELECT exercise_id FROM workout_exercises WHERE session_id = ?1)",
    )
    .bind(session.to_string())
    .execute(tx)
    .await?;
    Ok(())
}

/// The weight that the coach gave for an exercise of an open workout.
pub(crate) async fn weight_for(
    connection: &mut SqliteConnection,
    session: Uuid,
    exercise: &str,
) -> Result<Option<i64>, CoreError> {
    Ok(sqlx::query_scalar(
        "SELECT w.weight_g FROM coach_weights w JOIN coach_workouts c ON c.routine_id = w.routine_id
         WHERE c.session_id = ?1 AND w.exercise_id = ?2",
    )
    .bind(session.to_string())
    .bind(exercise)
    .fetch_optional(connection)
    .await?)
}

struct Reviewed {
    routine: Option<Uuid>,
    review: Option<CoachReview>,
    is_used: bool,
    /// Its day is still in the plan, and no later workout of that day exists.
    is_newest: bool,
}

async fn reviewed(connection: &mut SqliteConnection, session: Uuid) -> Result<Reviewed, CoreError> {
    let row: Option<(Option<String>, Option<String>, bool, bool)> = sqlx::query_as(
        "SELECT c.routine_id, c.review, c.applied_at_ms IS NOT NULL,
           EXISTS (SELECT 1 FROM coach_days d JOIN gym_routines r ON r.id = d.routine_id
             WHERE d.routine_id = c.routine_id AND r.archived_at_ms IS NULL)
           AND NOT EXISTS (SELECT 1 FROM coach_workouts o JOIN activity_sessions b ON b.id = o.session_id
             WHERE o.routine_id = c.routine_id AND b.status = 'COMPLETED' AND b.started_at_ms > a.started_at_ms)
         FROM coach_workouts c JOIN activity_sessions a ON a.id = c.session_id WHERE c.session_id = ?1",
    )
    .bind(session.to_string())
    .fetch_optional(connection)
    .await?;
    let Some((routine, review, is_used, is_newest)) = row else {
        return Ok(Reviewed { routine: None, review: None, is_used: false, is_newest: false });
    };
    let review = review.map(|text| serde_json::from_str(&text).map_err(|_| CoreError::Corrupt("review")));
    Ok(Reviewed {
        routine: routine.as_deref().map(id).transpose()?,
        review: review.transpose()?,
        is_used,
        is_newest,
    })
}

/// Names of own exercises are the person's words, so they are sent as `custom-1` and so on.
#[derive(Default)]
struct Names(Vec<Uuid>);

impl Names {
    fn of(&mut self, exercise: &Exercise) -> String {
        if !exercise.is_custom {
            return exercise.name.clone();
        }
        let place = self.0.iter().position(|id| *id == exercise.id).unwrap_or_else(|| {
            self.0.push(exercise.id);
            self.0.len() - 1
        });
        format!("custom-{}", place + 1)
    }
}

fn sets(sets: &[GymSet]) -> Vec<CoachSet> {
    sets.iter().map(|set| CoachSet { reps: set.reps, weight_g: set.weight_g }).collect()
}

/// Exactly what is sent for a review.
async fn body(
    connection: &mut SqliteConnection,
    now: &Now,
    session: Uuid,
    routine: Option<Uuid>,
    language: CoachLanguage,
) -> Result<CoachReviewBody, CoreError> {
    let row: Option<(bool, String, i64, Option<i64>)> = sqlx::query_as(
        "SELECT status = 'COMPLETED', local_date, started_at_ms, active_ms FROM activity_sessions
         WHERE id = ?1 AND source = 'GYM'",
    )
    .bind(session.to_string())
    .fetch_optional(&mut *connection)
    .await?;
    let (is_finished, day, started_at_ms, active_ms) = row.ok_or(CoreError::NotFound)?;
    if !is_finished {
        return Err(CoreError::ConflictIn("workout", "open"));
    }
    let mut names = Names::default();
    let mut exercises = Vec::new();
    let workout = gym::workout(connection, now, session).await?;
    for done in &workout.exercises {
        let before = gym::last_sets(connection, &done.exercise.id.to_string(), started_at_ms).await?;
        exercises.push(CoachDone {
            exercise: names.of(&done.exercise),
            muscle_group: done.exercise.muscle_group,
            target_sets: done.target_sets,
            target_reps: done.target_reps,
            rest_seconds: done.rest_seconds,
            sets: sets(&done.sets),
            last_sets: sets(&before),
        });
    }
    // Finishing a workout removed the exercises that were left out.
    let targets = match routine {
        Some(routine) => gym::routine_exercises(connection, &routine.to_string()).await?,
        None => Vec::new(),
    };
    for target in targets {
        if workout.exercises.iter().any(|done| done.exercise.id == target.exercise_id) {
            continue;
        }
        let exercise = gym::find_exercise(connection, target.exercise_id).await?;
        exercises.push(CoachDone {
            exercise: names.of(&exercise),
            muscle_group: exercise.muscle_group,
            target_sets: target.target_sets,
            target_reps: target.target_reps,
            rest_seconds: target.rest_seconds,
            sets: Vec::new(),
            last_sets: Vec::new(),
        });
    }
    let (planned, done) = kept_up(connection, now, stored_date(&day)?).await?;
    let minutes = (active_ms.unwrap_or(0) + 30_000) / 60_000;
    Ok(CoachReviewBody {
        service: agreement(connection).await?.map(|a| a.service).unwrap_or_default(),
        language,
        profile: profile(connection).await?,
        minutes: u32::try_from(minutes.clamp(0, MAX_MINUTES)).unwrap_or(0),
        exercises,
        planned,
        done,
    })
}

async fn workout_review(
    connection: &mut SqliteConnection,
    now: &Now,
    session: Uuid,
    language: CoachLanguage,
) -> Result<CoachWorkoutReview, CoreError> {
    let known = reviewed(connection, session).await?;
    let sent = body(connection, now, session, known.routine, language).await?;
    let has_changes = known.review.as_ref().is_some_and(|review| !review.changes.is_empty());
    let can_use = has_changes && known.is_newest && !known.is_used;
    Ok(CoachWorkoutReview { sent, review: known.review, can_use, is_used: known.is_used })
}

pub async fn coach_review_get(
    storage: &Storage,
    now: &Now,
    request: CoachAskReviewRequest,
) -> Result<CoachWorkoutReview, CoreError> {
    let mut connection = storage.reader().acquire().await?;
    workout_review(&mut connection, now, request.session_id, request.language).await
}

/// Takes over the targets of a review for the next workout of that day.
pub async fn coach_review_use(
    storage: &Storage,
    now: &Now,
    request: CoachWorkoutRequest,
) -> Result<CoachView, CoreError> {
    let mut tx = storage.writer().begin().await?;
    let known = reviewed(&mut tx, request.session_id).await?;
    let (Some(routine), Some(review), true, false) =
        (known.routine, known.review, known.is_newest, known.is_used)
    else {
        return Err(CoreError::NotFound);
    };
    for change in review.changes {
        let exercise = gym::built_in(&mut tx, &change.exercise).await?;
        let done = sqlx::query(
            "UPDATE gym_routine_exercises SET target_sets = ?3, target_reps = ?4, rest_seconds = ?5
             WHERE routine_id = ?1 AND exercise_id = ?2",
        )
        .bind(routine.to_string())
        .bind(exercise.to_string())
        .bind(change.sets)
        .bind(change.reps)
        .bind(change.rest_seconds)
        .execute(&mut *tx)
        .await?;
        // An exercise that the person had added only to this workout is not in the plan.
        if let Some(weight_g) = change.weight_g.filter(|_| done.rows_affected() > 0) {
            sqlx::query("INSERT OR REPLACE INTO coach_weights VALUES (?1, ?2, ?3)")
                .bind(routine.to_string())
                .bind(exercise.to_string())
                .bind(weight_g)
                .execute(&mut *tx)
                .await?;
        }
    }
    sqlx::query("UPDATE coach_workouts SET applied_at_ms = ?2 WHERE session_id = ?1")
        .bind(request.session_id.to_string())
        .bind(now.wall_ms)
        .execute(&mut *tx)
        .await?;
    let view = view(&mut tx, now).await?;
    tx.commit().await?;
    Ok(view)
}

// With the server

impl MobileCore {
    pub async fn coach_service(&self) -> Result<AiStatus, CoreError> {
        self.call(&self.signed_in().await?, Call::get("/ai")).await
    }

    /// A question to the coach. An agreement that names another service is worth nothing.
    async fn ask_coach<T: serde::de::DeserializeOwned>(
        &self,
        account: &Arc<Account>,
        call: Call,
    ) -> Result<T, CoreError> {
        let result = self.call(account, call.patient()).await;
        if matches!(&result, Err(error) if error.names("ai", "serviceChanged")) {
            sqlx::query("DELETE FROM coach_consent").execute(account.storage.writer()).await?;
        }
        result
    }

    /// The values are kept, so that they need not be entered again after a failure. The plan is not saved yet.
    pub async fn coach_ask_plan(
        &self,
        now: &Now,
        request: CoachAskPlanRequest,
    ) -> Result<CoachDraft, CoreError> {
        let CoachAskPlanRequest { profile, language } = request;
        profile.check()?;
        let account = self.signed_in().await?;
        let mut tx = account.storage.writer().begin().await?;
        let service = agreed_service(&mut tx).await?;
        save_profile(&mut tx, now.wall_ms, &profile).await?;
        tx.commit().await?;
        let body = CoachPlanBody { service, language, profile };
        let draft: CoachDraft = self.ask_coach(&account, Call::post("/ai/plan").body(&body)?).await?;
        draft.tidy(&body.profile).ok_or(CoreError::Unavailable("ai", "badAnswer"))
    }

    pub async fn coach_review_ask(
        &self,
        now: &Now,
        request: CoachAskReviewRequest,
    ) -> Result<CoachWorkoutReview, CoreError> {
        let (session, language) = (request.session_id, request.language);
        let account = self.signed_in().await?;
        let mut connection = account.storage.reader().acquire().await?;
        agreed_service(&mut connection).await?;
        let sent = workout_review(&mut connection, now, session, language).await?.sent;
        drop(connection);
        if sent.exercises.is_empty() {
            return Err(CoreError::ConflictIn("workout", "empty"));
        }
        let review: CoachReview = self.ask_coach(&account, Call::post("/ai/review").body(&sent)?).await?;
        let review = review.tidy(&sent).ok_or(CoreError::Unavailable("ai", "badAnswer"))?;
        let text = serde_json::to_string(&review).map_err(|_| CoreError::Corrupt("review"))?;
        let mut tx = account.storage.writer().begin().await?;
        // The person can have deleted the workout meanwhile.
        let done = sqlx::query(
            "INSERT INTO coach_workouts (session_id, review, reviewed_at_ms)
             SELECT id, ?2, ?3 FROM activity_sessions WHERE id = ?1
             ON CONFLICT (session_id) DO UPDATE SET review = excluded.review,
               reviewed_at_ms = excluded.reviewed_at_ms, applied_at_ms = NULL",
        )
        .bind(session.to_string())
        .bind(text)
        .bind(now.wall_ms)
        .execute(&mut *tx)
        .await?;
        if done.rows_affected() == 0 {
            return Err(CoreError::NotFound);
        }
        let answer = workout_review(&mut tx, now, session, language).await?;
        tx.commit().await?;
        Ok(answer)
    }

    // Administration. The server refuses everyone else. The key passes through here and is never stored.

    pub async fn ai_settings_get(&self) -> Result<AiSettings, CoreError> {
        self.call(&self.signed_in().await?, Call::get("/admin/ai")).await
    }

    pub async fn ai_settings_save(&self, request: AiSettingsRequest) -> Result<AiSettings, CoreError> {
        let call = Call::new(Method::PUT, "/admin/ai").body(&request)?;
        self.call(&self.signed_in().await?, call).await
    }

    pub async fn ai_models(&self, request: AiModelsRequest) -> Result<Vec<AiModel>, CoreError> {
        let call = Call::post("/admin/ai/models").body(&request)?.patient();
        self.call(&self.signed_in().await?, call).await
    }

    pub async fn ai_test(&self) -> Result<AiTest, CoreError> {
        self.call(&self.signed_in().await?, Call::post("/admin/ai/test").patient()).await
    }
}
