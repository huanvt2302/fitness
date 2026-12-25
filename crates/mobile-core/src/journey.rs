//! The journey (F16): months with their totals, milestones and one's own photos. It never leaves the phone.

use std::collections::BTreeMap;

use fitness_contracts::{
    Journey, JourneyMonth, JourneyPhoto, JourneyRequest, Milestone, MilestoneKind, Page, Post,
};
use fitness_domain::{ActivityType, journey};
use jiff::{Timestamp, civil::Date};
use sqlx::SqliteConnection;
use uuid::Uuid;

use crate::{
    CoreError, MobileCore, Now, Storage,
    api::Call,
    progress::{Counted, sum},
    social::{cache, cached},
    text::{id, invalid, stored_date},
};

/// The key in `social_cache` of the time when `own_posts` was read.
pub(crate) const OWN_POSTS: &str = "own-posts";
const MONTHS: usize = 6;
const PAGE: &str = "50";
const MAX_PAGES: usize = 20;

/// The first days of two months compare like the months.
fn month(day: Date) -> Date {
    day.first_of_month()
}

fn month_text(month: Date) -> String {
    month.strftime("%Y-%m").to_string()
}

#[derive(Default)]
struct Month {
    sessions: Vec<Counted>,
    milestones: Vec<Milestone>,
    photos: Vec<JourneyPhoto>,
}

pub async fn journey_get(storage: &Storage, request: JourneyRequest) -> Result<Journey, CoreError> {
    let before = match request.before {
        None => None,
        Some(text) => match format!("{text}-01").parse::<Date>() {
            Ok(day) if month_text(day) == text => Some(day),
            _ => return invalid("before", "invalid"),
        },
    };
    let mut connection = storage.reader().acquire().await?;
    let mut months: BTreeMap<Date, Month> = BTreeMap::new();
    let (ids, sessions) = sessions(&mut connection).await?;
    let workouts: Vec<_> = sessions
        .iter()
        .map(|session| journey::Workout {
            date: session.date,
            run_m: session.distance_m.filter(|_| session.activity_type == ActivityType::Running),
        })
        .collect();
    // All workouts are needed to know which one reached something.
    for reached in journey::milestones(&workouts) {
        let date = workouts[reached.workout].date;
        months.entry(month(date)).or_default().milestones.push(Milestone {
            kind: kind(reached.kind),
            value: reached.value,
            date: date.to_string(),
            session_id: id(&ids[reached.workout])?,
        });
    }
    for session in sessions {
        months.entry(month(session.date)).or_default().sessions.push(session);
    }
    for (date, photo) in photos(&mut connection).await? {
        months.entry(month(date)).or_default().photos.push(photo);
    }
    drop(connection);

    let mut newest =
        months.into_iter().rev().filter(|(month, _)| before.is_none_or(|before| *month < before));
    let shown: Vec<JourneyMonth> =
        newest.by_ref().take(MONTHS).map(|(date, month)| answer(date, month)).collect();
    let next_before = newest.next().and_then(|_| shown.last().map(|month| month.month.clone()));
    let read: Option<(bool, i64)> = cached(storage, OWN_POSTS).await?;
    Ok(Journey { months: shown, next_before, photos_read_at_ms: read.map(|(_, at)| at) })
}

/// Newest first, like the months.
fn answer(date: Date, mut month: Month) -> JourneyMonth {
    month.milestones.reverse();
    let sum = sum(&month.sessions);
    JourneyMonth {
        month: month_text(date),
        workouts: sum.workouts,
        active_ms: sum.active_ms,
        distance_m: sum.distance_m,
        without_distance: sum.without_distance,
        milestones: month.milestones,
        photos: month.photos,
    }
}

fn kind(kind: journey::MilestoneKind) -> MilestoneKind {
    match kind {
        journey::MilestoneKind::FirstWorkout => MilestoneKind::FirstWorkout,
        journey::MilestoneKind::WorkoutsTotal => MilestoneKind::WorkoutsTotal,
        journey::MilestoneKind::RunDistance => MilestoneKind::RunDistance,
        journey::MilestoneKind::RunDistanceTotal => MilestoneKind::RunDistanceTotal,
        journey::MilestoneKind::WeeksInARow => MilestoneKind::WeeksInARow,
    }
}

/// Every workout that counts, as in Progress, in the order in which they happened.
async fn sessions(connection: &mut SqliteConnection) -> Result<(Vec<String>, Vec<Counted>), CoreError> {
    let rows: Vec<(String, String, String, i64, Option<f64>)> = sqlx::query_as(
        "SELECT id, local_date, activity_type, active_ms, distance_m FROM activity_sessions
         WHERE status = 'COMPLETED' AND superseded_by IS NULL ORDER BY local_date, started_at_ms, id",
    )
    .fetch_all(connection)
    .await?;
    let mut ids = Vec::with_capacity(rows.len());
    let mut sessions = Vec::with_capacity(rows.len());
    for (id, date, kind, active_ms, distance_m) in rows {
        ids.push(id);
        let activity_type = ActivityType::parse(&kind).ok_or(CoreError::Corrupt("activity type"))?;
        sessions.push(Counted { date: stored_date(&date)?, activity_type, active_ms, distance_m });
    }
    Ok((ids, sessions))
}

async fn photos(connection: &mut SqliteConnection) -> Result<Vec<(Date, JourneyPhoto)>, CoreError> {
    let rows: Vec<(String, String, i32, i32, String)> = sqlx::query_as(
        "SELECT post_id, media_id, width, height, local_date FROM own_posts
         ORDER BY published_at_ms DESC, post_id DESC",
    )
    .fetch_all(connection)
    .await?;
    rows.into_iter()
        .map(|(post, media, width, height, date)| {
            let day = stored_date(&date)?;
            Ok((day, JourneyPhoto { post_id: id(&post)?, media_id: id(&media)?, width, height, date }))
        })
        .collect()
}

pub(crate) async fn forget_photo(storage: &Storage, post: Uuid) -> Result<(), CoreError> {
    sqlx::query("DELETE FROM own_posts WHERE post_id = ?1")
        .bind(post.to_string())
        .execute(storage.writer())
        .await?;
    Ok(())
}

impl MobileCore {
    /// Replaces the list of one's own photos, but only with a whole one.
    pub async fn journey_read_photos(&self, now: &Now) -> Result<(), CoreError> {
        let account = self.signed_in().await?;
        let (mut posts, mut cursor) = (Vec::new(), None::<String>);
        for _ in 0..MAX_PAGES {
            let call = Call::get(format!("/users/{}/posts", account.id));
            let page: Page<Post> =
                self.call(&account, call.query("limit", Some(PAGE)).query("cursor", cursor)).await?;
            posts.extend(page.items);
            cursor = page.next_cursor;
            if cursor.is_none() {
                break;
            }
        }
        account.note_own(&posts);
        let mut tx = account.storage.writer().begin().await?;
        sqlx::query("DELETE FROM own_posts").execute(&mut *tx).await?;
        for post in &posts {
            let Some(media) = post.media.first() else { continue };
            let at = Timestamp::from_millisecond(post.published_at_ms)
                .map_err(|_| CoreError::Unexpected("time of a post"))?;
            sqlx::query(
                "INSERT OR REPLACE INTO own_posts (post_id, media_id, width, height, published_at_ms, local_date)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            )
            .bind(post.id.to_string())
            .bind(media.media_id.to_string())
            .bind(media.width)
            .bind(media.height)
            .bind(post.published_at_ms)
            .bind(now.zone.to_datetime(at).date().to_string())
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        cache(&account.storage, OWN_POSTS, &true, now.wall_ms).await
    }
}
