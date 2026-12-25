use std::time::{SystemTime, UNIX_EPOCH};

use fitness_domain::stopwatch::Reading;
use jiff::{Timestamp, civil::Date, tz::TimeZone};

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

/// One moment, as a command sees it.
#[derive(Debug, Clone)]
pub struct Now {
    pub wall_ms: i64,
    pub mono_ms: u64,
    /// Android's `Settings.Global.BOOT_COUNT`, or -1 when it cannot be read.
    pub boot_count: i64,
    pub zone: TimeZone,
}

impl Now {
    #[must_use]
    pub fn read(clock: &dyn Clock, boot_count: i64, zone: TimeZone) -> Self {
        Self { wall_ms: clock.wall_ms(), mono_ms: clock.mono_ms(), boot_count, zone }
    }

    pub(crate) fn timestamp(&self) -> Timestamp {
        Timestamp::from_millisecond(self.wall_ms).unwrap_or(Timestamp::MIN)
    }

    pub(crate) fn today(&self) -> Date {
        self.zone.to_datetime(self.timestamp()).date()
    }

    pub(crate) fn reading(&self) -> Reading {
        Reading {
            wall_ms: self.wall_ms,
            mono_ms: i64::try_from(self.mono_ms).unwrap_or(i64::MAX),
            boot: self.boot_count,
        }
    }
}
