//! Year recap and training details.
#![allow(clippy::unwrap_used, clippy::expect_used)]
mod common;

use std::collections::{BTreeMap, BTreeSet};

use common::{HOME, at, refusal, req, storage};
use fitness_contracts::{MuscleGroup, Training, YearRecap};
use fitness_mobile_core::{
    Now, Storage,
    training::{recap_get, training_get},
};
use jiff::{ToSpan, civil::Date};
use serde_json::json;
use tempfile::TempDir;
use uuid::Uuid;

/// Wednesday.
fn june() -> Now {
    at("2026-06-10T15:00", HOME)
}

struct Record<'a> {
    day: &'a str,
    kind: &'a str,
    minutes: i64,
    distance_m: Option<f64>,
}

fn key(number: u32) -> String {
    Uuid::from_u128(0xA000 + u128::from(number)).to_string()
}

/// Rows straight into the tables, because recording 500 workouts would take long.
struct Book<'a> {
    store: &'a Storage,
    count: u32,
}

impl Book<'_> {
    async fn sql(&self, sql: &'static str, values: &[&str]) {
        let mut query = sqlx::query(sql);
        for value in values {
            query = query.bind((*value).to_owned());
        }
        query.execute(self.store.writer()).await.unwrap();
    }

    async fn add(&mut self, record: Record<'_>) -> String {
        self.count += 1;
        let id = key(self.count);
        let start = at(&format!("{}T10:00", record.day), HOME).wall_ms + i64::from(self.count);
        sqlx::query(
            "INSERT INTO activity_sessions (id, activity_type, source, status, started_at_ms, ended_at_ms,
               utc_offset_minutes, local_date, active_ms, distance_m, created_at_ms, updated_at_ms)
             VALUES (?1, ?2, 'MANUAL', 'COMPLETED', ?3, ?3 + ?5, 420, ?4, ?5, ?6, ?3, ?3)",
        )
        .bind(&id)
        .bind(record.kind)
        .bind(start)
        .bind(record.day)
        .bind(record.minutes * 60_000)
        .bind(record.distance_m)
        .execute(self.store.writer())
        .await
        .unwrap();
        id
    }

    async fn run(&mut self, day: &str, minutes: i64, distance_m: f64) -> String {
        self.add(Record { day, kind: "RUNNING", minutes, distance_m: Some(distance_m) }).await
    }

    /// Exercise 1 to 60 is from the list of the app. A weight of 0 stands for none.
    async fn gym(&mut self, day: &str, sets: &[(u32, u32, i64)]) -> String {
        let session = self.add(Record { day, kind: "GYM", minutes: 60, distance_m: None }).await;
        for (place, (exercise, reps, weight_g)) in sets.iter().enumerate() {
            let exercise = Uuid::parse_str(&format!("00000000-0000-4000-8000-{exercise:012}")).unwrap();
            let entry = Uuid::new_v4().to_string();
            sqlx::query("INSERT INTO workout_exercises VALUES (?1, ?2, ?3, ?4, NULL, NULL, NULL)")
                .bind(&entry)
                .bind(&session)
                .bind(exercise.to_string())
                .bind(place as i64)
                .execute(self.store.writer())
                .await
                .unwrap();
            sqlx::query("INSERT INTO workout_sets VALUES (?1, ?2, 0, ?3, NULLIF(?4, 0), 1)")
                .bind(Uuid::new_v4().to_string())
                .bind(&entry)
                .bind(reps)
                .bind(weight_g)
                .execute(self.store.writer())
                .await
                .unwrap();
        }
        session
    }

    /// Seconds for each kilometre. A negative number is one with a gap in the signal.
    async fn splits(&self, run: &str, seconds: &[i64], rest_m: f64) {
        sqlx::query(
            "INSERT INTO running_sessions (session_id, recorder_state, updated_at_ms) VALUES (?1, '{}', 1)",
        )
        .bind(run)
        .execute(self.store.writer())
        .await
        .unwrap();
        let whole = seconds.iter().map(|seconds| (1000.0, seconds.abs(), *seconds < 0));
        let rest = (rest_m > 0.0).then_some((rest_m, 1, false));
        for (place, (distance_m, seconds, has_gap)) in whole.chain(rest).enumerate() {
            sqlx::query("INSERT INTO run_splits VALUES (?1, ?2, ?3, ?4, NULL, ?5)")
                .bind(run)
                .bind(place as i64 + 1)
                .bind(distance_m)
                .bind(seconds * 1000)
                .bind(has_gap)
                .execute(self.store.writer())
                .await
                .unwrap();
        }
    }
}

async fn recap(store: &Storage, year: Option<i32>) -> YearRecap {
    recap_get(store, &june(), req(json!({ "year": year }))).await.unwrap().recap.unwrap()
}

async fn training(store: &Storage) -> Training {
    training_get(store, &june()).await.unwrap()
}

#[tokio::test]
async fn each_year_has_its_own_recap() {
    let dir = TempDir::new().unwrap();
    let store = storage(&dir).await;
    let none = recap_get(&store, &june(), req(json!({ "year": null }))).await.unwrap();
    assert_eq!((none.years.len(), none.recap), (0, None));

    let mut book = Book { store: &store, count: 0 };
    book.run("2025-09-20", 30, 5_000.0).await;
    // Wednesday and Friday of one week, in two years.
    book.run("2025-12-31", 40, 8_000.0).await;
    let first = book.run("2026-01-02", 25, 5_000.0).await;
    let copy = book.run("2026-01-02", 26, 5_100.0).await;
    book.sql("UPDATE activity_sessions SET superseded_by = ?1 WHERE id = ?2", &[&first, &copy]).await;
    book.add(Record { day: "2026-02-03", kind: "SWIMMING", minutes: 45, distance_m: None }).await;
    book.gym("2026-02-03", &[(1, 10, 60_000), (2, 8, 0)]).await;

    let now = recap(&store, None).await;
    assert_eq!((now.year, now.so_far, now.workouts, now.active_days), (2026, true, 3, 2));
    assert_eq!((now.best_weeks_in_a_row, now.without_distance, now.busiest_month), (1, 1, Some(2)));
    let months: Vec<_> = now.months.iter().map(|m| (m.month, m.workouts)).collect();
    assert_eq!(months, [(1, 1), (2, 2), (3, 0), (4, 0), (5, 0), (6, 0)]);
    let swim = now.types.iter().find(|t| t.workouts == 1 && t.active_ms == 45 * 60_000).unwrap();
    assert_eq!(swim.distance_m, None);
    assert!(now.records.iter().all(|r| r.date.starts_with("2026")));
    let gym = now.gym.unwrap();
    assert_eq!(
        (gym.sets, gym.sets_without_weight, gym.lifted_g, gym.exercises.len()),
        (2, 1, Some(600_000), 2)
    );

    let before = recap(&store, Some(2025)).await;
    assert_eq!((before.so_far, before.workouts, before.best_weeks_in_a_row), (false, 2, 1));
    let months: Vec<_> = before.months.iter().map(|m| (m.month, m.workouts)).collect();
    assert_eq!(months, [(9, 1), (10, 0), (11, 0), (12, 1)]);
    assert_eq!((before.busiest_month, before.gym), (Some(12), None));
    assert_eq!(before.records[0].value, 8_000.0);

    book.sql("DELETE FROM activity_sessions WHERE local_date < ?1", &["2026-01-01"]).await;
    assert_eq!(refusal(recap_get(&store, &june(), req(json!({ "year": 2025 }))).await), "not found");
    let years = recap_get(&store, &june(), req(json!({ "year": null }))).await.unwrap().years;
    assert_eq!(years, [2026]);
}

#[tokio::test]
async fn gym_work_by_muscle_and_week() {
    let dir = TempDir::new().unwrap();
    let store = storage(&dir).await;
    let empty = training(&store).await;
    assert_eq!((empty.muscles.len(), empty.gym_weeks.len(), empty.run_weeks.len()), (0, 0, 0));

    let mut book = Book { store: &store, count: 0 };
    book.gym("2026-06-09", &[(1, 10, 60_000), (1, 5, 80_000), (2, 8, 0)]).await;
    book.gym("2026-06-01", &[(3, 12, 0)]).await;
    book.gym("2026-05-06", &[(1, 10, 100_000)]).await;
    book.gym("2026-03-01", &[(1, 10, 100_000)]).await;
    book.sql(
        "UPDATE exercises SET archived_at_ms = 1 WHERE id = ?1",
        &["00000000-0000-4000-8000-000000000001"],
    )
    .await;

    let shown = training(&store).await;
    assert_eq!(shown.muscles.len(), 7);
    assert_eq!(shown.muscles[0].muscle_group, MuscleGroup::Chest);
    assert_eq!(shown.muscles.iter().map(|m| m.sets).sum::<u32>(), 4);
    let weeks: Vec<_> = shown.gym_weeks.iter().map(|w| (w.sets, w.sets_without_weight, w.lifted_g)).collect();
    assert_eq!(weeks.len(), 12);
    assert_eq!(shown.gym_weeks[11].week_start, "2026-06-08");
    assert_eq!(weeks[6], (1, 0, Some(1_000_000)));
    assert_eq!(weeks[9..], [(0, 0, Some(0)), (1, 1, None), (3, 1, Some(1_000_000))]);

    // Sets that are too old for the list of muscles still have their weeks.
    book.sql("DELETE FROM activity_sessions WHERE local_date > ?1", &["2026-05-10"]).await;
    let shown = training(&store).await;
    assert_eq!((shown.muscles.len(), shown.gym_weeks.len()), (0, 12));
}

#[tokio::test]
async fn pace_by_week_and_best_times() {
    let dir = TempDir::new().unwrap();
    let store = storage(&dir).await;
    let mut book = Book { store: &store, count: 0 };
    let five = book.run("2026-06-08", 25, 5_000.0).await;
    book.run("2026-06-09", 60, 10_000.0).await;
    // Impossible, too short, and not a run.
    book.run("2026-06-09", 1, 10_000.0).await;
    book.run("2026-06-09", 5, 900.0).await;
    book.add(Record { day: "2026-06-09", kind: "WALKING", minutes: 60, distance_m: Some(5_000.0) }).await;
    let old = book.run("2026-04-01", 40, 6_400.0).await;
    book.run("2026-02-01", 40, 6_400.0).await;

    let shown = training(&store).await;
    let weeks: Vec<_> = shown
        .run_weeks
        .iter()
        .map(|w| (w.week_start.as_str(), w.runs, w.distance_m, w.pace_s_per_km))
        .collect();
    assert_eq!(weeks, [("2026-06-08", 2, 15_000.0, 340), ("2026-03-30", 1, 6_400.0, 375)]);
    assert!(shown.best_runs.is_empty());

    book.splits(&old, &[400, 300, 310, 290, 300, 305], 400.0).await;
    book.splits(&five, &[250, 280, -200, 280, 280], 0.0).await;
    let best: Vec<_> = training(&store)
        .await
        .best_runs
        .into_iter()
        .map(|b| (b.kilometres, b.active_ms, b.session_id))
        .collect();
    let id = |text: &str| Uuid::parse_str(text).unwrap();
    assert_eq!(best, [(1, 250_000, id(&five)), (5, 1_505_000, id(&old))]);

    // Equal times: the earlier run. The time without a signal does not count for the pace.
    let later = book.run("2026-06-10", 5, 1_000.0).await;
    book.splits(&later, &[250], 0.0).await;
    book.sql("UPDATE running_sessions SET no_signal_ms = 60000 WHERE session_id = ?1", &[&later]).await;
    let shown = training(&store).await;
    assert_eq!(shown.best_runs[0].session_id, id(&five));
    assert_eq!((shown.run_weeks[0].runs, shown.run_weeks[0].pace_s_per_km), (3, 334));
}

/// Date, kind, minutes, distance, sets as (repetitions, grams).
type Invented = (Date, &'static str, i64, Option<f64>, Vec<(i64, i64)>);

/// 500 invented workouts over three years, compared with a slow and simple calculation.
#[tokio::test]
async fn many_records_match_a_second_calculation() {
    let dir = TempDir::new().unwrap();
    let store = storage(&dir).await;
    let mut book = Book { store: &store, count: 0 };
    let mut seed: u64 = 7;
    let mut next = |below: u64| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (seed >> 33) % below
    };
    let first: Date = "2024-02-10".parse().unwrap();
    let kinds = ["GYM", "RUNNING", "WALKING", "CYCLING", "SWIMMING", "OTHER"];
    let mut all: Vec<Invented> = Vec::new();
    for _ in 0..500 {
        let date = first.checked_add((next(850) as i64).days()).unwrap();
        let kind = kinds[next(6) as usize];
        let day = date.to_string();
        if kind == "GYM" {
            let sets: Vec<(u32, u32, i64)> = (0..next(5))
                .map(|_| (1 + next(9) as u32, 1 + next(12) as u32, next(4) as i64 * 20_000))
                .collect();
            book.gym(&day, &sets).await;
            let sets = sets.iter().map(|set| (i64::from(set.1), set.2)).collect();
            all.push((date, kind, 60, None, sets));
        } else {
            let minutes = 20 + next(60) as i64;
            let has_distance = kind != "OTHER" && next(4) > 0;
            let distance_m = has_distance.then(|| 500.0 + next(9_000) as f64);
            book.add(Record { day: &day, kind, minutes, distance_m }).await;
            all.push((date, kind, minutes, distance_m, vec![]));
        }
    }
    let lifted = |sets: &[(i64, i64)]| sets.iter().map(|(reps, grams)| reps * grams).sum::<i64>();

    let years: BTreeSet<i16> = all.iter().map(|w| w.0.year()).collect();
    assert_eq!(years.len(), 3);
    for year in years {
        let shown = recap(&store, Some(year.into())).await;
        let mine: Vec<_> = all.iter().filter(|w| w.0.year() == year).collect();
        assert_eq!(shown.workouts as usize, mine.len());
        assert_eq!(shown.active_ms, mine.iter().map(|w| w.2 * 60_000).sum::<i64>());
        assert_eq!(shown.active_days as usize, mine.iter().map(|w| w.0).collect::<BTreeSet<_>>().len());
        for month in &shown.months {
            let of_month = mine.iter().filter(|w| w.0.month() as u32 == month.month);
            assert_eq!(month.workouts as usize, of_month.count());
        }
        for total in &shown.types {
            let name = serde_json::to_value(total.activity_type).unwrap();
            let same: Vec<_> = mine.iter().filter(|w| name == w.1).collect();
            assert_eq!(total.workouts as usize, same.len());
            let distance: f64 = same.iter().filter_map(|w| w.3).sum();
            assert!((total.distance_m.unwrap_or(0.0) - distance).abs() < 0.001);
        }
        let unknown = mine.iter().filter(|w| w.3.is_none() && !["GYM", "OTHER"].contains(&w.1)).count();
        assert_eq!(shown.without_distance as usize, unknown);
        let longest = mine.iter().filter(|w| w.1 == "RUNNING").filter_map(|w| w.3).fold(0.0, f64::max);
        assert_eq!(shown.records[0].value, longest);
        let sets: Vec<_> = mine.iter().flat_map(|w| w.4.clone()).collect();
        let gym = shown.gym.unwrap();
        assert_eq!((gym.sets as usize, gym.lifted_g), (sets.len(), Some(lifted(&sets))));
    }

    let shown = training(&store).await;
    let monday =
        |date: Date| date.checked_sub((date.weekday().to_monday_zero_offset() as i64).days()).unwrap();
    let mut weeks: BTreeMap<String, (u32, f64, i64)> = BTreeMap::new();
    for w in &all {
        let Some(distance) = w.3.filter(|d| w.1 == "RUNNING" && *d >= 1000.0) else { continue };
        let week = monday(w.0);
        if ("2026-03-23".parse().unwrap()..="2026-06-08".parse::<Date>().unwrap()).contains(&week) {
            let sum = weeks.entry(week.to_string()).or_default();
            *sum = (sum.0 + 1, sum.1 + distance, sum.2 + w.2 * 60_000);
        }
    }
    let expected: Vec<_> = weeks
        .into_iter()
        .rev()
        .map(|(week, (runs, distance, ms))| (week, runs, (ms as f64 / distance).round() as u32))
        .collect();
    let found: Vec<_> =
        shown.run_weeks.iter().map(|w| (w.week_start.clone(), w.runs, w.pace_s_per_km)).collect();
    assert!(!expected.is_empty());
    assert_eq!(found, expected);
    for week in &shown.gym_weeks {
        let sets: Vec<_> = all
            .iter()
            .filter(|w| monday(w.0).to_string() == week.week_start)
            .flat_map(|w| w.4.clone())
            .collect();
        let sum = lifted(&sets);
        let expected = if !sets.is_empty() && sum == 0 { None } else { Some(sum) };
        assert_eq!((week.sets as usize, week.lifted_g), (sets.len(), expected));
    }
}
