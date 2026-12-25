//! The time of a workout without a running service: two clock readings are enough.

use crate::activity::{MAX_ACTIVITY_MS, ValidationError};

/// Above this difference the time of day was changed, not only corrected.
const CLOCK_TOLERANCE_MS: i64 = 5 * 60_000;

/// All clocks of the phone at one moment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reading {
    pub wall_ms: i64,
    /// Since the phone started, including sleep.
    pub mono_ms: i64,
    /// Changes with every start of the phone. Negative when unknown.
    pub boot: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stopwatch {
    pub running: bool,
    pub active_ms: i64,
    pub paused_ms: i64,
    /// When the current stretch, running or paused, began.
    pub since: Reading,
    /// The person should check the time before saving.
    pub uncertain: bool,
}

/// The values of a finished workout.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Finished {
    pub active_ms: i64,
    pub elapsed_ms: i64,
}

impl Stopwatch {
    #[must_use]
    pub fn start(at: Reading) -> Self {
        Self { running: true, active_ms: 0, paused_ms: 0, since: at, uncertain: false }
    }

    fn restarted(&self, at: Reading) -> bool {
        let another_boot = self.since.boot >= 0 && at.boot >= 0 && self.since.boot != at.boot;
        another_boot || at.mono_ms < self.since.mono_ms
    }

    fn stretch(&self, at: Reading) -> i64 {
        if self.restarted(at) {
            (at.wall_ms - self.since.wall_ms).max(0)
        } else {
            at.mono_ms - self.since.mono_ms
        }
    }

    fn begin_stretch(&mut self, at: Reading) {
        let stretch = self.stretch(at);
        if self.running {
            self.active_ms = self.active_ms.saturating_add(stretch);
        } else {
            self.paused_ms = self.paused_ms.saturating_add(stretch);
        }
        self.since = at;
    }

    /// Call before every other method. True when the result has to be saved: the clocks of another start of the
    /// phone, or of before a change of the time, cannot be used again.
    pub fn check(&mut self, at: Reading) -> bool {
        let restarted = self.restarted(at);
        let differs = !restarted
            && ((at.wall_ms - self.since.wall_ms) - (at.mono_ms - self.since.mono_ms)).abs()
                > CLOCK_TOLERANCE_MS;
        if !restarted && (!differs || self.uncertain) {
            return false;
        }
        self.begin_stretch(at);
        self.uncertain = true;
        true
    }

    #[must_use]
    pub fn active_ms(&self, at: Reading) -> i64 {
        self.active_ms.saturating_add(if self.running { self.stretch(at) } else { 0 })
    }

    pub fn set_running(&mut self, running: bool, at: Reading) {
        if self.running != running {
            self.begin_stretch(at);
            self.running = running;
        }
    }

    /// A pause at the end does not count. `corrected` replaces the measured active time.
    pub fn finish(mut self, corrected: Option<i64>, at: Reading) -> Result<Finished, ValidationError> {
        if self.running {
            self.begin_stretch(at);
        }
        let Some(active_ms) = corrected else {
            let elapsed_ms = self.active_ms.saturating_add(self.paused_ms);
            return Ok(Finished { active_ms: self.active_ms, elapsed_ms });
        };
        if !(0..=MAX_ACTIVITY_MS).contains(&active_ms) {
            return Err(ValidationError::new("activeMs", "outOfRange"));
        }
        let elapsed_ms = active_ms.saturating_add(self.paused_ms).min(MAX_ACTIVITY_MS);
        Ok(Finished { active_ms, elapsed_ms })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIN: i64 = 60_000;

    fn at(wall_min: i64, mono_min: i64, boot: i64) -> Reading {
        Reading { wall_ms: wall_min * MIN, mono_ms: mono_min * MIN, boot }
    }

    #[test]
    fn pauses_are_counted_apart_and_a_last_one_is_left_out() {
        let mut watch = Stopwatch::start(at(1000, 10, 1));
        watch.set_running(false, at(1020, 30, 1));
        watch.set_running(false, at(1025, 35, 1));
        assert_eq!(watch.active_ms(at(1030, 40, 1)), 20 * MIN);
        watch.set_running(true, at(1030, 40, 1));
        watch.set_running(true, at(1035, 45, 1));
        watch.set_running(false, at(1045, 55, 1));
        let done = watch.finish(None, at(1100, 110, 1)).unwrap();
        assert_eq!(done, Finished { active_ms: 35 * MIN, elapsed_ms: 45 * MIN });
    }

    #[test]
    fn a_restart_is_seen_by_the_boot_count_or_the_clock() {
        // From minute 5 after one start to minute 10 after the next, three hours later.
        for (boot, later, mono) in [(1, 2, 10), (-1, -1, 3), (1, -1, 3), (-1, 2, 3)] {
            let mut watch = Stopwatch::start(at(1000, 5, boot));
            let now = at(1180, mono, later);
            assert!(watch.check(now));
            assert!(watch.uncertain);
            assert_eq!(watch.active_ms(now), 180 * MIN);
            assert_eq!(watch.active_ms(at(1190, mono + 10, later)), 190 * MIN);
            assert!(!watch.check(at(1190, mono + 10, later)));
        }
        // The clock of the day was set back meanwhile.
        let mut watch = Stopwatch::start(at(1000, 5, 1));
        assert!(watch.check(at(900, 1, 2)));
        assert_eq!(watch.active_ms(at(900, 1, 2)), 0);
    }

    #[test]
    fn a_changed_clock_keeps_the_measured_time_and_asks_once() {
        for shift in [-60, 60] {
            let mut watch = Stopwatch::start(at(1000, 5, 1));
            assert!(!watch.check(at(1015, 15, 1)), "five minutes are not more than five");
            let now = at(1010 + shift, 15, 1);
            assert!(watch.check(now));
            assert_eq!(watch.active_ms(now), 10 * MIN);
            assert!(!watch.check(at(1020 + shift, 25, 1)));
            assert_eq!(watch.active_ms(at(1020 + shift, 25, 1)), 20 * MIN);
        }
    }

    #[test]
    fn a_corrected_time_wins_and_the_whole_stays_below_two_days() {
        let mut watch = Stopwatch::start(at(0, 0, 1));
        watch.set_running(false, at(60, 60, 1));
        watch.set_running(true, at(60 * 60, 60 * 60, 1));
        let end = at(61 * 60, 61 * 60, 1);
        assert_eq!(watch.finish(None, end).unwrap().elapsed_ms, 61 * 60 * MIN);
        let done = watch.finish(Some(30 * MIN), end).unwrap();
        assert_eq!(done, Finished { active_ms: 30 * MIN, elapsed_ms: MAX_ACTIVITY_MS });
        for wrong in [-1, MAX_ACTIVITY_MS + 1] {
            assert_eq!(watch.finish(Some(wrong), end).unwrap_err().field, "activeMs");
        }
    }
}
