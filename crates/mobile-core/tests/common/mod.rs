#![allow(dead_code)]
use std::sync::atomic::{AtomicI64, AtomicU64, Ordering::SeqCst};

use fitness_mobile_core::{Clock, Storage};
use tempfile::TempDir;
use uuid::Uuid;

pub const ACCOUNT: Uuid = Uuid::from_u128(1);
pub const NOW: i64 = 1_800_000_000_000;

pub async fn storage(dir: &TempDir) -> Storage {
    Storage::open(dir.path(), ACCOUNT).await.unwrap()
}

pub struct TestClock {
    mono: AtomicU64,
    wall: AtomicI64,
}

impl TestClock {
    pub fn new() -> Self {
        Self { mono: AtomicU64::new(1_000_000), wall: AtomicI64::new(NOW) }
    }
    pub fn advance(&self, seconds: u64) {
        self.mono.fetch_add(seconds * 1000, SeqCst);
        self.wall.fetch_add(seconds as i64 * 1000, SeqCst);
    }
    pub fn reboot(&self) {
        self.mono.store(5_000, SeqCst);
    }
}

impl Clock for TestClock {
    fn mono_ms(&self) -> u64 {
        self.mono.load(SeqCst)
    }
    fn wall_ms(&self) -> i64 {
        self.wall.load(SeqCst)
    }
}
