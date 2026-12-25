//! Owns the active run. Both the interface and the Android service call it.

use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering::SeqCst},
};

use fitness_contracts::{ActiveRun, RecoveryChoice, RunState};
use fitness_domain::{
    activity::local_date,
    fitness::recorder::{RecorderLimits, RecorderState, RunRecorder, Sample, SampleOutcome},
};
use sqlx::SqliteConnection;
use tokio::sync::{Mutex, watch};
use uuid::Uuid;

use crate::{Clock, CoreError, Storage};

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

    pub async fn start(&self, utc_offset_minutes: i32) -> Result<ActiveRun, CoreError> {
        let mut slot = self.open.lock().await;
        if slot.is_some() {
            return Err(CoreError::Conflict("a run is already open"));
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
        sqlx::query(
            "INSERT INTO activity_sessions (id, activity_type, source, status, started_at_ms,
               utc_offset_minutes, local_date, created_at_ms, updated_at_ms)
             VALUES (?1, 'RUNNING', 'GPS', 'RECORDING', ?2, ?3, ?4, ?2, ?2)",
        )
        .bind(open.id.to_string())
        .bind(wall)
        .bind(utc_offset_minutes)
        .bind(local_date(wall, utc_offset_minutes))
        .execute(&mut *tx)
        .await
        .map_err(|e| match &e {
            sqlx::Error::Database(db) if db.is_unique_violation() => {
                CoreError::Conflict("another activity is open")
            }
            _ => e.into(),
        })?;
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
        next.recorder.heartbeat(self.clock.mono_ms(), self.clock.wall_ms());
        self.save(&mut tx, &next).await?;
        tx.commit().await?;
        Ok(self.publish(&mut slot, next))
    }

    pub async fn command(&self, id: Uuid, command: RunCommand) -> Result<ActiveRun, CoreError> {
        let mut slot = self.open.lock().await;
        let mut next = Self::expect_open(&slot, id)?.clone();
        let (mono, wall) = (self.clock.mono_ms(), self.clock.wall_ms());
        match command {
            RunCommand::Pause => next.recorder.pause(mono, wall)?,
            RunCommand::Resume => next.recorder.resume(mono, wall)?,
            RunCommand::Finish => next.recorder.finish(mono, wall)?,
            RunCommand::Discard => next.recorder.discard()?,
        }
        let mut tx = self.storage.writer().begin().await?;
        self.save(&mut tx, &next).await?;
        if command == RunCommand::Discard {
            // A discarded route has no reason to stay on the phone.
            sqlx::query("DELETE FROM activity_sessions WHERE id = ?1")
                .bind(id.to_string())
                .execute(&mut *tx)
                .await?;
        }
        tx.commit().await?;
        Ok(self.publish(&mut slot, next))
    }

    pub async fn recover(&self, id: Uuid, choice: RecoveryChoice) -> Result<ActiveRun, CoreError> {
        let interrupted = self.current().await.is_some_and(|run| run.state == RunState::Interrupted);
        if !interrupted {
            return Err(CoreError::Conflict("the run is not interrupted"));
        }
        let command = match choice {
            RecoveryChoice::Resume => RunCommand::Resume,
            RecoveryChoice::Save => RunCommand::Finish,
            RecoveryChoice::Discard => RunCommand::Discard,
        };
        self.command(id, command).await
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
            self.save(&mut tx, &open).await?;
            tx.commit().await?;
        }
        let mut slot = self.open.lock().await;
        self.publish(&mut slot, open);
        Ok(())
    }

    async fn save(&self, connection: &mut SqliteConnection, open: &Open) -> Result<(), CoreError> {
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
               rejected_points = ?5, gap_ms = ?6, updated_at_ms = ?7 WHERE session_id = ?1",
        )
        .bind(open.id.to_string())
        .bind(encode(recorder)?)
        .bind(recorder.segment())
        .bind(recorder.accepted())
        .bind(recorder.rejected())
        .bind(to_i64(recorder.gap_ms()))
        .bind(now)
        .execute(connection)
        .await?;
        Ok(())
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
            has_signal: recorder.has_recent_signal(mono),
            gap_ms: to_i64(recorder.gap_ms()),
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

fn encode(recorder: &RunRecorder) -> Result<String, CoreError> {
    serde_json::to_string(recorder).map_err(|_| CoreError::Corrupt("recorder state"))
}

fn to_i64(value: u64) -> i64 {
    i64::try_from(value).unwrap_or(i64::MAX)
}
