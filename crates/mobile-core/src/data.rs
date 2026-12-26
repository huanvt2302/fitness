//! What is stored on this phone, and deleting all of it.

use fitness_contracts::{DataCounts, DataOverview};
use sqlx::SqliteConnection;

use crate::{CoreError, MobileCore, Storage, workouts::ACTIVITY_OPEN};

pub(crate) async fn has_open_activity(connection: &mut SqliteConnection) -> Result<bool, CoreError> {
    Ok(sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM activity_sessions WHERE status IN ('RECORDING','PAUSED','INTERRUPTED'))",
    )
    .fetch_one(connection)
    .await?)
}

async fn overview(storage: &Storage) -> Result<DataOverview, CoreError> {
    let mut connection = storage.reader().acquire().await?;
    let sql = [
        "SELECT COUNT(*) FROM activity_sessions WHERE status = 'COMPLETED'",
        "SELECT COUNT(*) FROM running_sessions r JOIN activity_sessions a ON a.id = r.session_id
         WHERE a.status = 'COMPLETED' AND EXISTS (SELECT 1 FROM route_points p WHERE p.session_id = a.id)",
        "SELECT COUNT(*) FROM workout_sets s JOIN workout_exercises w ON w.id = s.workout_exercise_id
         JOIN activity_sessions a ON a.id = w.session_id WHERE a.status = 'COMPLETED'",
        "SELECT COUNT(*) FROM gym_routines",
        "SELECT COUNT(*) FROM exercises WHERE is_custom = 1",
        "SELECT COUNT(*) FROM workout_schedules WHERE cancelled_at_ms IS NULL",
        "SELECT COUNT(*) FROM fitness_goals",
        "SELECT COUNT(*) FROM habits",
        "SELECT COUNT(*) FROM daily_steps",
        "SELECT COUNT(*) FROM activity_sessions WHERE status = 'COMPLETED' AND source = 'HEALTH_CONNECT'",
    ];
    let mut numbers = [0_u32; 10];
    for (number, sql) in numbers.iter_mut().zip(sql) {
        *number = sqlx::query_scalar(sql).fetch_one(&mut *connection).await?;
    }
    let [activities, routes, sets, routines, exercises, plans, goals, habits, step_days, imported] = numbers;
    let first_date =
        sqlx::query_scalar("SELECT MIN(local_date) FROM activity_sessions WHERE status = 'COMPLETED'")
            .fetch_one(&mut *connection)
            .await?;
    let pages: i64 = sqlx::query_scalar("PRAGMA page_count").fetch_one(&mut *connection).await?;
    let page: i64 = sqlx::query_scalar("PRAGMA page_size").fetch_one(&mut *connection).await?;
    let last_export_at_ms =
        sqlx::query_scalar("SELECT saved_at_ms FROM data_exports").fetch_optional(&mut *connection).await?;
    Ok(DataOverview {
        counts: DataCounts { activities, routes, sets, routines, exercises, plans, goals, habits, step_days },
        imported,
        first_date,
        database_bytes: pages.saturating_mul(page),
        last_export_at_ms,
    })
}

/// Deleting an activity, plan, routine or habit also deletes everything below it.
const DELETE_ALL: [&str; 16] = [
    "DELETE FROM coach_consent",
    "DELETE FROM personal_profile",
    "DELETE FROM companion",
    "DELETE FROM coach_plan",
    "DELETE FROM coach_days",
    "DELETE FROM activity_sessions",
    "DELETE FROM workout_schedules",
    "DELETE FROM gym_routines",
    "DELETE FROM exercises WHERE is_custom = 1",
    "DELETE FROM fitness_goals",
    "DELETE FROM habits",
    "DELETE FROM imported_health_records",
    "DELETE FROM daily_steps",
    "DELETE FROM reminder_settings",
    "DELETE FROM data_exports",
    // Otherwise the next import would bring 30 days back.
    "UPDATE health_connection SET connected = 0, read_types = '', changes_token = NULL,
       last_attempt_ms = NULL, last_success_ms = NULL, last_failed = 0",
];

impl MobileCore {
    pub async fn data_overview(&self) -> Result<DataOverview, CoreError> {
        overview(&self.signed_in().await?.storage).await
    }

    /// Deletes all fitness records on this phone. Account, posts, drafts and phone settings stay.
    pub async fn data_delete_local(&self) -> Result<DataOverview, CoreError> {
        let account = self.signed_in().await?;
        let storage = &account.storage;
        let mut tx = storage.writer().begin().await?;
        if has_open_activity(&mut tx).await? {
            return Err(ACTIVITY_OPEN);
        }
        for sql in DELETE_ALL {
            sqlx::query(sql).execute(&mut *tx).await?;
        }
        tx.commit().await?;
        storage.empty_journal().await;
        overview(storage).await
    }
}
