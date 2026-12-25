//! Turns raw location samples into distance and active time.
//!
//! All durations use the phone's monotonic clock, so changing the time of day has no effect.
//! Nothing is interpolated: time without a usable signal adds no distance.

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
pub struct RecorderLimits {
    pub max_accuracy_m: f32,
    pub max_speed_m_s: f64,
    pub max_signal_gap_ms: u64,
    /// Smaller movements are treated as GPS noise while standing still.
    pub min_step_m: f64,
}

impl Default for RecorderLimits {
    fn default() -> Self {
        Self { max_accuracy_m: 30.0, max_speed_m_s: 12.5, max_signal_gap_ms: 30_000, min_step_m: 3.0 }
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
        self.last_mono_ms = self.last_mono_ms.max(sample.mono_ms);
        self.last_wall_ms = sample.wall_ms;

        let valid = sample.latitude.is_finite()
            && sample.longitude.is_finite()
            && (-90.0..=90.0).contains(&sample.latitude)
            && (-180.0..=180.0).contains(&sample.longitude);
        // An unknown accuracy is not proof of a good one.
        let accurate = sample.accuracy_m.is_some_and(|a| a >= 0.0 && a <= self.limits.max_accuracy_m);
        if !valid || !accurate {
            return self.reject(Rejection::Inaccurate);
        }

        let gap = self
            .last_signal_mono_ms
            .is_some_and(|last| sample.mono_ms - last > self.limits.max_signal_gap_ms);
        if gap && self.anchor.take().is_some() {
            self.segment += 1;
        }

        if let Some(anchor) = self.anchor {
            let step = haversine_m(anchor.latitude, anchor.longitude, sample.latitude, sample.longitude);
            let seconds = (sample.mono_ms - anchor.mono_ms) as f64 / 1000.0;
            if step > self.limits.max_speed_m_s * seconds {
                return self.reject(Rejection::Implausible);
            }
            self.last_signal_mono_ms = Some(sample.mono_ms);
            if step < self.limits.min_step_m {
                return SampleOutcome::Stationary;
            }
            self.distance_m += step;
        }
        self.last_signal_mono_ms = Some(sample.mono_ms);
        self.anchor = Some(sample);
        self.accepted += 1;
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
        }
        self.segment += 1;
        self.anchor = None;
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

    /// Finishing an interrupted run ends it at the last saved moment.
    pub fn finish(&mut self, mono_ms: u64, wall_ms: i64) -> Result<(), TransitionError> {
        self.require(
            &[RecorderState::Recording, RecorderState::Paused, RecorderState::Interrupted],
            "finish",
        )?;
        if self.state != RecorderState::Interrupted {
            self.touch(mono_ms, wall_ms);
        }
        self.bank();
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

    #[must_use]
    pub fn active_ms(&self, mono_ms: u64) -> u64 {
        let current = self
            .running_since_mono_ms
            .map_or(0, |since| mono_ms.max(self.last_mono_ms).saturating_sub(since));
        self.banked_active_ms + current
    }

    #[must_use]
    pub fn state(&self) -> RecorderState {
        self.state
    }

    /// `None` until two usable points exist. That is unknown, not zero.
    #[must_use]
    pub fn distance_m(&self) -> Option<f64> {
        (self.accepted > 0 && self.last_or_past_signal()).then_some(self.distance_m)
    }

    #[must_use]
    pub fn pace_s_per_km(&self, mono_ms: u64) -> Option<u32> {
        average_pace_s_per_km(self.active_ms(mono_ms), self.distance_m()?)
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

    fn last_or_past_signal(&self) -> bool {
        self.last_signal_mono_ms.is_some() || self.distance_m > 0.0
    }

    fn touch(&mut self, mono_ms: u64, wall_ms: i64) {
        self.last_mono_ms = self.last_mono_ms.max(mono_ms);
        self.last_wall_ms = wall_ms;
    }

    fn bank(&mut self) {
        if let Some(since) = self.running_since_mono_ms.take() {
            self.banked_active_ms += self.last_mono_ms.saturating_sub(since);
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
