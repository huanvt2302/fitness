//! Measures storing and reading 100,000 route points. Phase 0 spike S4.
//! Usage: storage_benchmark <folder> [key]
#![allow(clippy::unwrap_used, clippy::print_stdout)]

use std::{path::PathBuf, sync::Arc, time::Instant};

use fitness_domain::fitness::recorder::Sample;
use fitness_mobile_core::{Clock, Storage, runs::RunService};
use uuid::Uuid;

const POINTS: u32 = 100_000;
const BATCH: u32 = 5;

struct FixedClock;

impl Clock for FixedClock {
    fn mono_ms(&self) -> u64 {
        1000
    }
    fn wall_ms(&self) -> i64 {
        1_800_000_000_000
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let mut args = std::env::args().skip(1);
    let dir = PathBuf::from(args.next().unwrap());
    let key = args.next();
    let account = Uuid::now_v7();

    let start = Instant::now();
    let storage = Storage::open_with_key(&dir, account, key.as_deref()).await.unwrap();
    println!("open and migrate: {:?}", start.elapsed());

    let runs = RunService::new(storage.clone(), Arc::new(FixedClock)).await.unwrap();
    let id = runs.start(0).await.unwrap().session_id;
    let mut batches = Vec::new();
    let start = Instant::now();
    for batch in 0..POINTS / BATCH {
        let samples: Vec<_> = (batch * BATCH..(batch + 1) * BATCH)
            .map(|n| Sample {
                mono_ms: 1000 + u64::from(n) * 1000,
                wall_ms: 1_800_000_000_000 + i64::from(n) * 1000,
                latitude: f64::from(n) * 3.0 / 111_195.0,
                longitude: 0.0,
                accuracy_m: Some(5.0),
                altitude_m: None,
            })
            .collect();
        let one = Instant::now();
        runs.append(id, &samples).await.unwrap();
        batches.push(one.elapsed());
    }
    let total = start.elapsed();
    batches.sort();
    println!(
        "write {POINTS} points in {} transactions: {total:?}, median {:?}, 99% {:?}",
        batches.len(),
        batches[batches.len() / 2],
        batches[batches.len() * 99 / 100]
    );

    let start = Instant::now();
    let rows: Vec<(f64, f64)> =
        sqlx::query_as("SELECT latitude, longitude FROM route_points WHERE session_id = ? ORDER BY seq")
            .bind(id.to_string())
            .fetch_all(storage.reader())
            .await
            .unwrap();
    println!("read {} points: {:?}", rows.len(), start.elapsed());
    storage.close().await;

    let file = dir.join(format!("account-{account}.db"));
    let readable = std::fs::read(&file).unwrap().starts_with(b"SQLite format 3");
    println!(
        "size: {} KB, readable without a key: {readable}",
        std::fs::metadata(&file).unwrap().len() / 1024
    );
    let start = Instant::now();
    Storage::open_with_key(&dir, account, key.as_deref()).await.unwrap();
    println!("reopen: {:?}", start.elapsed());
}
