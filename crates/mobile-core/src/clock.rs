use std::time::{SystemTime, UNIX_EPOCH};

/// Time is injected so that every rule can be tested.
pub trait Clock: Send + Sync {
    /// Milliseconds since the phone started, including sleep. Matches Android's `elapsedRealtime`.
    fn mono_ms(&self) -> u64;
    /// UTC milliseconds.
    fn wall_ms(&self) -> i64;
}

#[derive(Debug, Clone, Copy, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn mono_ms(&self) -> u64 {
        #[cfg(any(target_os = "android", target_os = "linux"))]
        let id = rustix::time::ClockId::Boottime;
        #[cfg(not(any(target_os = "android", target_os = "linux")))]
        let id = rustix::time::ClockId::Monotonic;
        let time = rustix::time::clock_gettime(id);
        time.tv_sec.unsigned_abs() * 1000 + (time.tv_nsec / 1_000_000).unsigned_abs()
    }

    fn wall_ms(&self) -> i64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
    }
}
