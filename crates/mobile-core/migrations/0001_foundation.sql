-- Phase 0 tables from docs/DATABASE_SCHEMA.md. The rest arrive with their features.

CREATE TABLE gym_routines (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 80),
  archived_at_ms INTEGER,
  created_at_ms INTEGER NOT NULL,
  updated_at_ms INTEGER NOT NULL
);

CREATE TABLE workout_schedules (
  id TEXT PRIMARY KEY,
  title TEXT NOT NULL,
  activity_type TEXT NOT NULL,
  routine_id TEXT REFERENCES gym_routines(id) ON DELETE SET NULL,
  start_date TEXT NOT NULL,
  end_date TEXT,
  local_time TEXT NOT NULL,
  weekday_mask INTEGER NOT NULL CHECK (weekday_mask BETWEEN 0 AND 127),
  planned_minutes INTEGER CHECK (planned_minutes > 0),
  reminder_minutes_before INTEGER CHECK (reminder_minutes_before >= 0),
  is_rest_day INTEGER NOT NULL DEFAULT 0 CHECK (is_rest_day IN (0,1)),
  cancelled_at_ms INTEGER,
  created_at_ms INTEGER NOT NULL,
  updated_at_ms INTEGER NOT NULL
);

CREATE TABLE activity_sessions (
  id TEXT PRIMARY KEY,
  activity_type TEXT NOT NULL CHECK (activity_type IN ('GYM','RUNNING','WALKING','CYCLING','SWIMMING','OTHER')),
  title TEXT CHECK (length(title) <= 100),
  source TEXT NOT NULL CHECK (source IN ('MANUAL','TIMER','GYM','GPS','HEALTH_CONNECT')),
  status TEXT NOT NULL CHECK (status IN ('RECORDING','PAUSED','INTERRUPTED','COMPLETED','DISCARDED')),
  started_at_ms INTEGER NOT NULL,
  ended_at_ms INTEGER,
  utc_offset_minutes INTEGER NOT NULL,
  local_date TEXT NOT NULL,
  active_ms INTEGER CHECK (active_ms >= 0),
  distance_m REAL CHECK (distance_m >= 0),
  avg_heart_rate_bpm INTEGER CHECK (avg_heart_rate_bpm BETWEEN 20 AND 260),
  notes TEXT CHECK (length(notes) <= 2000),
  superseded_by TEXT REFERENCES activity_sessions(id) ON DELETE SET NULL,
  overlap_reviewed INTEGER NOT NULL DEFAULT 0 CHECK (overlap_reviewed IN (0,1)),
  schedule_id TEXT REFERENCES workout_schedules(id) ON DELETE SET NULL,
  created_at_ms INTEGER NOT NULL,
  updated_at_ms INTEGER NOT NULL,
  CHECK (ended_at_ms IS NULL OR ended_at_ms >= started_at_ms),
  CHECK (status <> 'COMPLETED' OR (ended_at_ms IS NOT NULL AND active_ms IS NOT NULL))
);

CREATE INDEX activity_by_date ON activity_sessions (local_date, activity_type);

-- At most one activity can be in progress.
CREATE UNIQUE INDEX one_open_activity ON activity_sessions ((1))
  WHERE status IN ('RECORDING','PAUSED','INTERRUPTED');

CREATE TABLE running_sessions (
  session_id TEXT PRIMARY KEY REFERENCES activity_sessions(id) ON DELETE CASCADE,
  recorder_state TEXT NOT NULL,
  current_segment INTEGER NOT NULL DEFAULT 0,
  accepted_points INTEGER NOT NULL DEFAULT 0,
  rejected_points INTEGER NOT NULL DEFAULT 0,
  gap_ms INTEGER NOT NULL DEFAULT 0 CHECK (gap_ms >= 0),
  updated_at_ms INTEGER NOT NULL
);

CREATE TABLE route_points (
  session_id TEXT NOT NULL REFERENCES running_sessions(session_id) ON DELETE CASCADE,
  seq INTEGER NOT NULL,
  segment INTEGER NOT NULL,
  recorded_at_ms INTEGER NOT NULL,
  latitude REAL NOT NULL CHECK (latitude BETWEEN -90 AND 90),
  longitude REAL NOT NULL CHECK (longitude BETWEEN -180 AND 180),
  accuracy_m REAL,
  altitude_m REAL,
  PRIMARY KEY (session_id, seq)
) WITHOUT ROWID;

CREATE TABLE imported_health_records (
  external_id TEXT PRIMARY KEY,
  record_type TEXT NOT NULL CHECK (record_type IN ('EXERCISE','STEPS','DISTANCE','HEART_RATE')),
  source_package TEXT NOT NULL,
  source_device TEXT,
  session_id TEXT REFERENCES activity_sessions(id) ON DELETE CASCADE,
  start_ms INTEGER NOT NULL,
  end_ms INTEGER NOT NULL,
  payload_json TEXT NOT NULL,
  external_modified_ms INTEGER NOT NULL,
  imported_at_ms INTEGER NOT NULL
);

CREATE INDEX imported_by_time ON imported_health_records (record_type, start_ms);

CREATE TABLE health_sync_state (
  record_type TEXT PRIMARY KEY,
  changes_token TEXT,
  token_issued_at_ms INTEGER,
  last_success_ms INTEGER,
  last_error_code TEXT
);

CREATE TABLE schedule_exceptions (
  schedule_id TEXT NOT NULL REFERENCES workout_schedules(id) ON DELETE CASCADE,
  original_date TEXT NOT NULL,
  action TEXT NOT NULL CHECK (action IN ('SKIP','MOVE')),
  new_date TEXT,
  new_local_time TEXT,
  PRIMARY KEY (schedule_id, original_date),
  CHECK (action <> 'MOVE' OR new_date IS NOT NULL)
);

CREATE TABLE scheduled_notifications (
  -- Never reused, because Android remembers alarms by this number.
  alarm_id INTEGER PRIMARY KEY AUTOINCREMENT,
  schedule_id TEXT NOT NULL REFERENCES workout_schedules(id) ON DELETE CASCADE,
  occurrence_date TEXT NOT NULL,
  fire_at_ms INTEGER NOT NULL,
  state TEXT NOT NULL CHECK (state IN ('SCHEDULED','SHOWN','SNOOZED')),
  UNIQUE (schedule_id, occurrence_date)
);
