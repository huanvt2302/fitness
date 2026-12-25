//! Turns raw location samples into distance and active time.
//!
//! All durations use the phone's monotonic clock, so changing the time of day has no effect.
//! Nothing is interpolated: time without a usable signal adds no distance.

use std::collections::VecDeque;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::{average_pace_s_per_km, haversine_m};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RecorderState {
    Recording,
    Paused,
    Interrupted,
    Completed,
    Discarded,
}

impl RecorderState {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Recording => "RECORDING",
            Self::Paused => "PAUSED",
            Self::Interrupted => "INTERRUPTED",
            Self::Completed => "COMPLETED",
            Self::Discarded => "DISCARDED",
        }
    }
}

/// Starting values, to be tuned with measurements from real devices.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RecorderLimits {
    pub max_accuracy_m: f32,
    pub max_speed_m_s: f64,
    pub max_signal_gap_ms: u64,
    /// Smaller movements are treated as GPS noise while standing still. So are those below half of the accuracy.
    pub min_step_m: f64,
    /// So many positions in a row that are only too fast mean that the point before them was wrong.
    pub max_implausible: u32,
    /// After a longer silence nobody was recording.
    pub max_silence_ms: u64,
    /// How far back the current pace looks.
    pub pace_window_ms: u64,
}

impl Default for RecorderLimits {
    fn default() -> Self {
        Self {
            max_accuracy_m: 30.0,
            max_speed_m_s: 12.5,
            max_signal_gap_ms: 30_000,
            min_step_m: 3.0,
            max_implausible: 5,
            max_silence_ms: 60_000,
            pace_window_ms: 30_000,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Sample {
    pub mono_ms: u64,
    pub wall_ms: i64,
    pub latitude: f64,
    pub longitude: f64,
    pub accuracy_m: Option<f32>,
    pub altitude_m: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SampleOutcome {
    /// Save this point in the given segment.
    Accepted {
        segment: u32,
    },
    /// Good signal, but no real movement.
    Stationary,
    Rejected(Rejection),
    /// The recorder is not recording.
    Ignored,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rejection {
    Inaccurate,
    OutOfOrder,
    Implausible,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("cannot {action} while {}", state.as_str())]
pub struct TransitionError {
    pub state: RecorderState,
    pub action: &'static str,
}

const SPLIT_M: f64 = 1000.0;
/// A current pace needs this much time and distance.
const MIN_PACE_MS: u64 = 15_000;
const MIN_PACE_M: f64 = 20.0;
const PACE_STEP_S: f64 = 5.0;

/// One kilometre of a run, or the rest at its end.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Split {
    pub position: u32,
    pub distance_m: f64,
    pub active_ms: u64,
    pub pace_s_per_km: Option<u32>,
    pub has_gap: bool,
}

/// The kilometre that is being run.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
struct OpenSplit {
    position: u32,
    distance_m: f64,
    /// Active time of the run when this kilometre began.
    since_active_ms: u64,
    no_signal_ms: u64,
    has_gap: bool,
}

impl OpenSplit {
    fn new(position: u32, distance_m: f64, since_active_ms: u64) -> Self {
        Self { position, distance_m, since_active_ms, no_signal_ms: 0, has_gap: false }
    }

    fn close(self, distance_m: f64, at_active_ms: u64) -> Split {
        let active_ms = at_active_ms.saturating_sub(self.since_active_ms);
        Split {
            position: self.position,
            distance_m,
            active_ms,
            pace_s_per_km: average_pace_s_per_km(active_ms.saturating_sub(self.no_signal_ms), distance_m),
            has_gap: self.has_gap,
        }
    }
}

/// The whole state is serializable and is saved with every batch of points.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RunRecorder {
    state: RecorderState,
    limits: RecorderLimits,
    started_wall_ms: i64,
    segment: u32,
    /// Active time from earlier recording periods.
    banked_active_ms: u64,
    /// Start of the current recording period.
    running_since_mono_ms: Option<u64>,
    last_mono_ms: u64,
    last_wall_ms: i64,
    anchor: Option<Sample>,
    last_signal_mono_ms: Option<u64>,
    distance_m: f64,
    accepted: u32,
    rejected: u32,
    gap_ms: u64,
    // Runs left open by the first version of the app do not have what follows.
    #[serde(default)]
    no_signal_ms: u64,
    /// Refused in a row only for their speed.
    #[serde(default)]
    implausible: u32,
    /// `None`: this run began without measuring its kilometres.
    #[serde(default)]
    split: Option<OpenSplit>,
    #[serde(default)]
    last_split: Option<Split>,
    #[serde(skip)]
    closed: Vec<Split>,
    /// Time and distance of the points saved last.
    #[serde(skip)]
    recent: VecDeque<(u64, f64)>,
}

impl RunRecorder {
    #[must_use]
    pub fn start(mono_ms: u64, wall_ms: i64, limits: RecorderLimits) -> Self {
        Self {
            state: RecorderState::Recording,
            limits,
            started_wall_ms: wall_ms,
            segment: 0,
            banked_active_ms: 0,
            running_since_mono_ms: Some(mono_ms),
            last_mono_ms: mono_ms,
            last_wall_ms: wall_ms,
            anchor: None,
            last_signal_mono_ms: None,
            distance_m: 0.0,
            accepted: 0,
            rejected: 0,
            gap_ms: 0,
            no_signal_ms: 0,
            implausible: 0,
            split: Some(OpenSplit::new(1, 0.0, 0)),
            last_split: None,
            closed: Vec::new(),
            recent: VecDeque::new(),
        }
    }

    pub fn add(&mut self, sample: Sample) -> SampleOutcome {
        let Some(since) = self.running_since_mono_ms.filter(|_| self.state == RecorderState::Recording)
        else {
            return SampleOutcome::Ignored;
        };
        // A sample measured before a resume belongs to the pause.
        if sample.mono_ms < since || self.last_signal_mono_ms.is_some_and(|last| sample.mono_ms <= last) {
            return self.reject(Rejection::OutOfOrder);
        }
        self.touch(sample.mono_ms, sample.wall_ms);

        let valid = sample.latitude.is_finite()
            && sample.longitude.is_finite()
            && (-90.0..=90.0).contains(&sample.latitude)
            && (-180.0..=180.0).contains(&sample.longitude);
        // An unknown accuracy is not proof of a good one.
        let accurate = sample.accuracy_m.is_some_and(|a| a >= 0.0 && a <= self.limits.max_accuracy_m);
        if !valid || !accurate {
            return self.reject(Rejection::Inaccurate);
        }
        if self.close_signal_gap(sample.mono_ms) {
            self.break_line();
        }

        if let Some(anchor) = self.anchor {
            let step = haversine_m(anchor.latitude, anchor.longitude, sample.latitude, sample.longitude);
            let accuracy = anchor.accuracy_m.unwrap_or_default().max(sample.accuracy_m.unwrap_or_default());
            let min_step = self.limits.min_step_m.max(f64::from(accuracy) / 2.0);
            let reach = |since: u64| self.limits.max_speed_m_s * (sample.mono_ms - since) as f64 / 1000.0;
            // The last saved point can be old after standing still, so the time since the last signal counts too.
            let last = self.last_signal_mono_ms.unwrap_or(anchor.mono_ms);
            if step > reach(anchor.mono_ms) || step > reach(last) + min_step {
                self.implausible += 1;
                if self.implausible < self.limits.max_implausible {
                    return self.reject(Rejection::Implausible);
                }
                self.break_line();
                self.mark_split();
            } else if step < min_step {
                self.implausible = 0;
                self.last_signal_mono_ms = Some(sample.mono_ms);
                self.forget_old_pace(sample.mono_ms);
                return SampleOutcome::Stationary;
            } else {
                self.advance(step, anchor.mono_ms, sample.mono_ms);
            }
        }
        self.implausible = 0;
        self.last_signal_mono_ms = Some(sample.mono_ms);
        self.anchor = Some(sample);
        self.accepted += 1;
        self.recent.push_back((sample.mono_ms, self.distance_m));
        self.forget_old_pace(sample.mono_ms);
        SampleOutcome::Accepted { segment: self.segment }
    }

    pub fn pause(&mut self, mono_ms: u64, wall_ms: i64) -> Result<(), TransitionError> {
        self.require(&[RecorderState::Recording], "pause")?;
        self.touch(mono_ms, wall_ms);
        self.bank();
        self.state = RecorderState::Paused;
        Ok(())
    }

    pub fn resume(&mut self, mono_ms: u64, wall_ms: i64) -> Result<(), TransitionError> {
        self.require(&[RecorderState::Paused, RecorderState::Interrupted], "resume")?;
        if self.state == RecorderState::Interrupted {
            let lost = wall_ms.saturating_sub(self.last_wall_ms).max(0);
            self.gap_ms = self.gap_ms.saturating_add(lost.unsigned_abs());
            self.mark_split();
        }
        self.break_line();
        self.last_signal_mono_ms = None;
        self.running_since_mono_ms = Some(mono_ms);
        // The monotonic clock restarts when the phone does, so it may be lower than before.
        self.last_mono_ms = mono_ms;
        self.last_wall_ms = wall_ms;
        self.state = RecorderState::Recording;
        Ok(())
    }

    /// Called at start-up for a session left open by a lost process.
    /// Active time ends at the last saved moment, because later time is unknown.
    pub fn interrupt(&mut self) -> Result<(), TransitionError> {
        self.require(&[RecorderState::Recording, RecorderState::Paused], "interrupt")?;
        self.bank();
        self.state = RecorderState::Interrupted;
        Ok(())
    }

    /// Finishing a paused or interrupted run ends it at the last saved moment. No position stays in the state.
    pub fn finish(&mut self, mono_ms: u64, wall_ms: i64) -> Result<(), TransitionError> {
        self.require(
            &[RecorderState::Recording, RecorderState::Paused, RecorderState::Interrupted],
            "finish",
        )?;
        if self.state == RecorderState::Recording {
            self.touch(mono_ms, wall_ms);
        }
        self.bank();
        self.anchor = None;
        if let Some(open) = self.split.take().filter(|open| open.distance_m > 0.0) {
            self.keep(open.close(open.distance_m, self.banked_active_ms));
        }
        self.state = RecorderState::Completed;
        Ok(())
    }

    pub fn discard(&mut self) -> Result<(), TransitionError> {
        self.require(
            &[RecorderState::Recording, RecorderState::Paused, RecorderState::Interrupted],
            "discard",
        )?;
        self.bank();
        self.state = RecorderState::Discarded;
        Ok(())
    }

    /// Records that the service is alive even when no sample arrives.
    pub fn heartbeat(&mut self, mono_ms: u64, wall_ms: i64) {
        if self.state == RecorderState::Recording {
            self.touch(mono_ms, wall_ms);
        }
    }

    /// Stops at the last saved moment while nobody records.
    #[must_use]
    pub fn active_ms(&self, mono_ms: u64) -> u64 {
        self.active_at(self.effective(mono_ms))
    }

    /// Recording, but without a sign of life for too long.
    #[must_use]
    pub fn is_silent(&self, mono_ms: u64) -> bool {
        self.state == RecorderState::Recording
            && mono_ms.saturating_sub(self.last_mono_ms) > self.limits.max_silence_ms
    }

    #[must_use]
    pub fn state(&self) -> RecorderState {
        self.state
    }

    /// `None` until there was a usable position. That is unknown, not zero.
    #[must_use]
    pub fn distance_m(&self) -> Option<f64> {
        (self.accepted > 0).then_some(self.distance_m)
    }

    /// Average over the time with a signal.
    #[must_use]
    pub fn pace_s_per_km(&self, mono_ms: u64) -> Option<u32> {
        let quiet = self.no_signal_ms + self.quiet_ms(self.effective(mono_ms));
        average_pace_s_per_km(self.active_ms(mono_ms).saturating_sub(quiet), self.distance_m()?)
    }

    /// Over the last seconds, in steps of 5 s. `None` while standing, paused or without a signal.
    #[must_use]
    pub fn current_pace_s_per_km(&self, mono_ms: u64) -> Option<u32> {
        let last = self.last_signal_mono_ms.filter(|_| self.has_recent_signal(mono_ms))?;
        let (since, from_m) = *self.recent.front()?;
        let (time, distance) = (last.saturating_sub(since), self.distance_m - from_m);
        if self.state != RecorderState::Recording || time < MIN_PACE_MS || distance < MIN_PACE_M {
            return None;
        }
        Some(((time as f64 / distance / PACE_STEP_S).round() * PACE_STEP_S) as u32)
    }

    /// Kilometres that ended since the last call.
    pub fn take_splits(&mut self) -> Vec<Split> {
        std::mem::take(&mut self.closed)
    }

    #[must_use]
    pub fn last_split(&self) -> Option<Split> {
        self.last_split
    }

    /// Part of the active time without a usable position.
    #[must_use]
    pub fn no_signal_ms(&self) -> u64 {
        self.no_signal_ms
    }

    #[must_use]
    pub fn has_recent_signal(&self, mono_ms: u64) -> bool {
        self.last_signal_mono_ms
            .is_some_and(|last| mono_ms.saturating_sub(last) <= self.limits.max_signal_gap_ms)
    }

    #[must_use]
    pub fn started_wall_ms(&self) -> i64 {
        self.started_wall_ms
    }
    #[must_use]
    pub fn last_wall_ms(&self) -> i64 {
        self.last_wall_ms
    }
    #[must_use]
    pub fn segment(&self) -> u32 {
        self.segment
    }
    #[must_use]
    pub fn accepted(&self) -> u32 {
        self.accepted
    }
    #[must_use]
    pub fn rejected(&self) -> u32 {
        self.rejected
    }
    #[must_use]
    pub fn gap_ms(&self) -> u64 {
        self.gap_ms
    }

    fn effective(&self, mono_ms: u64) -> u64 {
        if self.is_silent(mono_ms) { self.last_mono_ms } else { mono_ms.max(self.last_mono_ms) }
    }

    fn active_at(&self, mono_ms: u64) -> u64 {
        self.banked_active_ms + self.running_since_mono_ms.map_or(0, |since| mono_ms.saturating_sub(since))
    }

    /// Moves the clock. After a long silence the active time ends where it was saved last and starts again now.
    fn touch(&mut self, mono_ms: u64, wall_ms: i64) {
        if self.is_silent(mono_ms) {
            self.gap_ms += mono_ms - self.last_mono_ms;
            self.bank();
            self.break_line();
            self.mark_split();
            self.running_since_mono_ms = Some(mono_ms);
        }
        self.last_mono_ms = self.last_mono_ms.max(mono_ms);
        self.last_wall_ms = wall_ms;
    }

    /// Ends the current recording period.
    fn bank(&mut self) {
        self.close_signal_gap(self.last_mono_ms);
        self.banked_active_ms = self.active_at(self.last_mono_ms);
        self.running_since_mono_ms = None;
        self.last_signal_mono_ms = None;
        self.recent.clear();
    }

    /// Time without a usable position until now, if it is long enough to be a gap.
    fn quiet_ms(&self, mono_ms: u64) -> u64 {
        let quiet = self
            .running_since_mono_ms
            .map(|since| mono_ms.saturating_sub(self.last_signal_mono_ms.unwrap_or(since)));
        quiet.filter(|quiet| *quiet > self.limits.max_signal_gap_ms).unwrap_or(0)
    }

    fn close_signal_gap(&mut self, mono_ms: u64) -> bool {
        let quiet = self.quiet_ms(mono_ms);
        if quiet == 0 {
            return false;
        }
        self.no_signal_ms += quiet;
        if let Some(split) = &mut self.split {
            split.no_signal_ms += quiet;
        }
        self.mark_split();
        true
    }

    /// The next point starts a new line, and nothing between the two is counted.
    fn break_line(&mut self) {
        if self.anchor.take().is_some() {
            self.segment += 1;
        }
        self.implausible = 0;
        self.recent.clear();
    }

    fn mark_split(&mut self) {
        if let Some(split) = &mut self.split {
            split.has_gap = true;
        }
    }

    /// Adds a step and ends the kilometre inside it. A step is always much shorter than a kilometre.
    fn advance(&mut self, step_m: f64, from_mono_ms: u64, to_mono_ms: u64) {
        self.distance_m += step_m;
        let Some(open) = self.split.as_mut() else { return };
        let left = SPLIT_M - open.distance_m;
        if step_m < left {
            open.distance_m += step_m;
            return;
        }
        let ended = *open;
        let share = (to_mono_ms - from_mono_ms) as f64 * left / step_m;
        let at = self.active_at(from_mono_ms + share.round() as u64);
        self.split = Some(OpenSplit::new(ended.position + 1, step_m - left, at));
        self.keep(ended.close(SPLIT_M, at));
    }

    fn keep(&mut self, split: Split) {
        self.closed.push(split);
        self.last_split = Some(split);
    }

    fn forget_old_pace(&mut self, mono_ms: u64) {
        let oldest = mono_ms.saturating_sub(self.limits.pace_window_ms);
        while self.recent.front().is_some_and(|(at, _)| *at < oldest) {
            self.recent.pop_front();
        }
    }

    fn reject(&mut self, reason: Rejection) -> SampleOutcome {
        self.rejected += 1;
        SampleOutcome::Rejected(reason)
    }

    fn require(&self, allowed: &[RecorderState], action: &'static str) -> Result<(), TransitionError> {
        if allowed.contains(&self.state) {
            Ok(())
        } else {
            Err(TransitionError { state: self.state, action })
        }
    }
}
