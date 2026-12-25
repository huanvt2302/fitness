//! Owns the active run. Both the interface and the Android service call it.

use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering::SeqCst},
};

use fitness_contracts::{ActiveRun, OccurrenceRef, RunSplit, RunState};
use fitness_domain::{
    activity::local_date,
    fitness::recorder::{RecorderLimits, RecorderState, RunRecorder, Sample, SampleOutcome, Split},
};
use sqlx::SqliteConnection;
use tokio::sync::{Mutex, watch};
use uuid::Uuid;

use crate::{
    Clock, CoreError, Now, Storage,
    overlap::resolve,
    plans::link,
    text::invalid,
    workouts::{ACTIVITY_OPEN, or_open},
};

/// A forgotten run would empty the battery.
const MAX_RUN_ACTIVE_MS: u64 = 24 * 60 * 60 * 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunCommand {
    Pause,
    Resume,
    Finish,
    Discard,
}

#[derive(Clone)]
struct Open {
    id: Uuid,
    recorder: RunRecorder,
    next_seq: i64,
}

pub struct RunService {
    storage: Storage,
    clock: Arc<dyn Clock>,
    open: Mutex<Option<Open>>,
    /// Set while the account is being closed. Changed only with `open` locked.
    sealed: AtomicBool,
    progress: watch::Sender<Option<ActiveRun>>,
}

impl RunService {
    /// Loads a run left open by a lost process and marks it as interrupted.
    pub async fn new(storage: Storage, clock: Arc<dyn Clock>) -> Result<Self, CoreError> {
        let service = Self {
            storage,
            clock,
            open: Mutex::new(None),
            sealed: AtomicBool::new(false),
            progress: watch::Sender::new(None),
        };
        service.load_unfinished().await?;
        Ok(service)
    }

    /// The latest state. The interface may miss updates and still show the right one.
    #[must_use]
    pub fn subscribe(&self) -> watch::Receiver<Option<ActiveRun>> {
        self.progress.subscribe()
    }

    pub async fn current(&self) -> Option<ActiveRun> {
        self.open.lock().await.as_ref().map(|open| self.view(open))
    }

    /// Refuses new runs, so that the account can be closed. Fails while a run is unfinished.
    pub(crate) async fn seal(&self) -> Result<(), CoreError> {
        let slot = self.open.lock().await;
        if slot.is_some() {
            return Err(CoreError::ConflictIn("run", "unfinished"));
        }
        self.sealed.store(true, SeqCst);
        Ok(())
    }

    pub(crate) async fn unseal(&self) {
        let _slot = self.open.lock().await;
        self.sealed.store(false, SeqCst);
    }

    /// Fails when a run, timer or gym workout is open. `start` checks it again.
    pub async fn check_free(&self) -> Result<(), CoreError> {
        let open: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM activity_sessions WHERE status IN ('RECORDING','PAUSED','INTERRUPTED'))",
        )
        .fetch_one(self.storage.reader())
        .await?;
        if open { Err(ACTIVITY_OPEN) } else { Ok(()) }
    }

    /// `plan` is the planned workout that this run is, with the time zone to look it up.
    pub async fn start(
        &self,
        utc_offset_minutes: i32,
        plan: Option<(&Now, OccurrenceRef)>,
    ) -> Result<ActiveRun, CoreError> {
        if !(-18 * 60..=18 * 60).contains(&utc_offset_minutes) {
            return invalid("utcOffsetMinutes", "outOfRange");
        }
        let mut slot = self.open.lock().await;
        if slot.is_some() {
            return Err(ACTIVITY_OPEN);
        }
        if self.sealed.load(SeqCst) {
            return Err(CoreError::Unauthenticated);
        }
        let (mono, wall) = (self.clock.mono_ms(), self.clock.wall_ms());
        let open = Open {
            id: Uuid::now_v7(),
            recorder: RunRecorder::start(mono, wall, RecorderLimits::default()),
            next_seq: 0,
        };
        let mut tx = self.storage.writer().begin().await?;
        let (title, occurrence) = match plan {
            Some((now, occurrence)) => (Some(link(&mut tx, now, &occurrence).await?), Some(occurrence)),
            None => (None, None),
        };
        sqlx::query(
            "INSERT INTO activity_sessions (id, activity_type, source, status, started_at_ms,
               utc_offset_minutes, local_date, title, schedule_id, occurrence_date, created_at_ms, updated_at_ms)
             VALUES (?1, 'RUNNING', 'GPS', 'RECORDING', ?2, ?3, ?4, ?5, ?6, ?7, ?2, ?2)",
        )
        .bind(open.id.to_string())
        .bind(wall)
        .bind(utc_offset_minutes)
        .bind(local_date(wall, utc_offset_minutes))
        .bind(title)
        .bind(occurrence.as_ref().map(|o| o.schedule_id.to_string()))
        .bind(occurrence.as_ref().map(|o| &o.original_date))
        .execute(&mut *tx)
        .await
        .map_err(or_open)?;
        sqlx::query(
            "INSERT INTO running_sessions (session_id, recorder_state, updated_at_ms) VALUES (?1, ?2, ?3)",
        )
        .bind(open.id.to_string())
        .bind(encode(&open.recorder)?)
        .bind(wall)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(self.publish(&mut slot, open))
    }

    /// Saves points and totals together. Memory changes only after the commit.
    pub async fn append(&self, id: Uuid, samples: &[Sample]) -> Result<ActiveRun, CoreError> {
        let mut slot = self.open.lock().await;
        let mut next = Self::expect_open(&slot, id)?.clone();
        let mut tx = self.storage.writer().begin().await?;
        for sample in samples {
            if let SampleOutcome::Accepted { segment } = next.recorder.add(*sample) {
                sqlx::query(
                    "INSERT INTO route_points (session_id, seq, segment, recorded_at_ms, latitude, longitude,
                       accuracy_m, altitude_m) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                )
                .bind(id.to_string())
                .bind(next.next_seq)
                .bind(segment)
                .bind(sample.wall_ms)
                .bind(sample.latitude)
                .bind(sample.longitude)
                .bind(sample.accuracy_m)
                .bind(sample.altitude_m)
                .execute(&mut *tx)
                .await?;
                next.next_seq += 1;
            }
        }
        // An empty batch still proves that recording is alive.
        let (mono, wall) = (self.clock.mono_ms(), self.clock.wall_ms());
        next.recorder.heartbeat(mono, wall);
        if next.recorder.state() == RecorderState::Recording
            && next.recorder.active_ms(mono) >= MAX_RUN_ACTIVE_MS
        {
            next.recorder.pause(mono, wall)?;
        }
        self.save(&mut tx, &mut next).await?;
        tx.commit().await?;
        Ok(self.publish(&mut slot, next))
    }

    pub async fn command(&self, id: Uuid, command: RunCommand) -> Result<ActiveRun, CoreError> {
        let mut slot = self.open.lock().await;
        let mut next = Self::expect_open(&slot, id)?.clone();
        let (mono, wall) = (self.clock.mono_ms(), self.clock.wall_ms());
        match command {
            RunCommand::Pause => next.recorder.pause(mono, wall)?,
            RunCommand::Resume if next.recorder.active_ms(mono) >= MAX_RUN_ACTIVE_MS => {
                return Err(CoreError::ConflictIn("run", "tooLong"));
            }
            RunCommand::Resume => next.recorder.resume(mono, wall)?,
            RunCommand::Finish => next.recorder.finish(mono, wall)?,
            RunCommand::Discard => next.recorder.discard()?,
        }
        let mut tx = self.storage.writer().begin().await?;
        self.save(&mut tx, &mut next).await?;
        if command == RunCommand::Discard {
            // A discarded route has no reason to stay on the phone.
            sqlx::query("DELETE FROM activity_sessions WHERE id = ?1")
                .bind(id.to_string())
                .execute(&mut *tx)
                .await?;
        }
        tx.commit().await?;
        if command == RunCommand::Discard {
            self.storage.empty_journal().await;
        }
        Ok(self.publish(&mut slot, next))
    }

    /// Nobody saved anything for a while, although the run is recording.
    pub async fn needs_service(&self) -> bool {
        let mono = self.clock.mono_ms();
        self.open.lock().await.as_ref().is_some_and(|open| open.recorder.is_silent(mono))
    }

    async fn load_unfinished(&self) -> Result<(), CoreError> {
        let row: Option<(String, String, i64)> = sqlx::query_as(
            "SELECT r.session_id, r.recorder_state,
                    COALESCE((SELECT MAX(seq) + 1 FROM route_points p WHERE p.session_id = r.session_id), 0)
             FROM running_sessions r JOIN activity_sessions a ON a.id = r.session_id
             WHERE a.status IN ('RECORDING','PAUSED','INTERRUPTED')",
        )
        .fetch_optional(self.storage.reader())
        .await?;
        let Some((id, state, next_seq)) = row else { return Ok(()) };
        let mut open = Open {
            id: Uuid::parse_str(&id).map_err(|_| CoreError::Corrupt("run id"))?,
            recorder: serde_json::from_str(&state).map_err(|_| CoreError::Corrupt("recorder state"))?,
            next_seq,
        };
        if open.recorder.state() != RecorderState::Interrupted {
            open.recorder.interrupt()?;
            let mut tx = self.storage.writer().begin().await?;
            self.save(&mut tx, &mut open).await?;
            tx.commit().await?;
        }
        let mut slot = self.open.lock().await;
        self.publish(&mut slot, open);
        Ok(())
    }

    async fn save(&self, connection: &mut SqliteConnection, open: &mut Open) -> Result<(), CoreError> {
        let splits = open.recorder.take_splits();
        let recorder = &open.recorder;
        let ended = (recorder.state() == RecorderState::Completed)
            .then(|| recorder.last_wall_ms().max(recorder.started_wall_ms()));
        let now = self.clock.wall_ms();
        sqlx::query(
            "UPDATE activity_sessions SET status = ?2, ended_at_ms = ?3, active_ms = ?4, distance_m = ?5,
               updated_at_ms = ?6 WHERE id = ?1",
        )
        .bind(open.id.to_string())
        .bind(recorder.state().as_str())
        .bind(ended)
        .bind(to_i64(recorder.active_ms(0)))
        .bind(recorder.distance_m())
        .bind(now)
        .execute(&mut *connection)
        .await?;
        sqlx::query(
            "UPDATE running_sessions SET recorder_state = ?2, current_segment = ?3, accepted_points = ?4,
               rejected_points = ?5, gap_ms = ?6, updated_at_ms = ?7, no_signal_ms = ?8 WHERE session_id = ?1",
        )
        .bind(open.id.to_string())
        .bind(encode(recorder)?)
        .bind(recorder.segment())
        .bind(recorder.accepted())
        .bind(recorder.rejected())
        .bind(to_i64(recorder.gap_ms()))
        .bind(now)
        .bind(to_i64(recorder.no_signal_ms()))
        .execute(&mut *connection)
        .await?;
        for split in splits {
            sqlx::query("INSERT INTO run_splits VALUES (?1, ?2, ?3, ?4, ?5, ?6)")
                .bind(open.id.to_string())
                .bind(split.position)
                .bind(split.distance_m)
                .bind(to_i64(split.active_ms))
                .bind(split.pace_s_per_km)
                .bind(split.has_gap)
                .execute(&mut *connection)
                .await?;
        }
        if ended.is_some() { resolve(connection, open.id).await } else { Ok(()) }
    }

    fn expect_open(slot: &Option<Open>, id: Uuid) -> Result<&Open, CoreError> {
        slot.as_ref().filter(|open| open.id == id).ok_or(CoreError::NotFound)
    }

    fn view(&self, open: &Open) -> ActiveRun {
        let (recorder, mono) = (&open.recorder, self.clock.mono_ms());
        ActiveRun {
            session_id: open.id,
            state: match recorder.state() {
                RecorderState::Recording => RunState::Recording,
                RecorderState::Paused => RunState::Paused,
                RecorderState::Interrupted => RunState::Interrupted,
                RecorderState::Completed => RunState::Completed,
                RecorderState::Discarded => RunState::Discarded,
            },
            started_at_ms: recorder.started_wall_ms(),
            active_ms: to_i64(recorder.active_ms(mono)),
            distance_m: recorder.distance_m(),
            pace_s_per_km: recorder.pace_s_per_km(mono),
            current_pace_s_per_km: recorder.current_pace_s_per_km(mono),
            has_signal: recorder.has_recent_signal(mono),
            gap_ms: to_i64(recorder.gap_ms()),
            no_signal_ms: to_i64(recorder.no_signal_ms()),
            last_split: recorder.last_split().map(split),
            saved_points: recorder.accepted(),
        }
    }

    fn publish(&self, slot: &mut Option<Open>, open: Open) -> ActiveRun {
        let view = self.view(&open);
        let finished = matches!(view.state, RunState::Completed | RunState::Discarded);
        *slot = (!finished).then_some(open);
        self.progress.send_replace(Some(view.clone()));
        view
    }
}

fn split(split: Split) -> RunSplit {
    RunSplit {
        position: split.position,
        distance_m: split.distance_m,
        active_ms: to_i64(split.active_ms),
        pace_s_per_km: split.pace_s_per_km,
        has_gap: split.has_gap,
    }
}

fn encode(recorder: &RunRecorder) -> Result<String, CoreError> {
    serde_json::to_string(recorder).map_err(|_| CoreError::Corrupt("recorder state"))
}

fn to_i64(value: u64) -> i64 {
    i64::try_from(value).unwrap_or(i64::MAX)
}
