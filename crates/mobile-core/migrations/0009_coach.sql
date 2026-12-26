-- The AI coach (specs/phase-8-design.md). Everything here stays on the phone until the person asks the coach.

-- No row means: nothing may be sent. Belongs to this phone, so it is not in an export.
CREATE TABLE coach_consent (
  id INTEGER PRIMARY KEY CHECK (id = 1),
  -- The name of the service that the person agreed to.
  service TEXT NOT NULL,
  after_each_workout INTEGER NOT NULL CHECK (after_each_workout IN (0,1)),
  agreed_at_ms INTEGER NOT NULL
);

CREATE TABLE coach_profile (
  id INTEGER PRIMARY KEY CHECK (id = 1),
  height_cm INTEGER NOT NULL CHECK (height_cm BETWEEN 120 AND 230),
  weight_g INTEGER NOT NULL CHECK (weight_g BETWEEN 30000 AND 300000),
  goal TEXT NOT NULL,
  level TEXT NOT NULL,
  equipment TEXT NOT NULL,
  minutes INTEGER NOT NULL CHECK (minutes BETWEEN 20 AND 120),
  -- Bit 0 is Monday.
  weekday_mask INTEGER NOT NULL CHECK (weekday_mask BETWEEN 1 AND 126),
  updated_at_ms INTEGER NOT NULL
);

CREATE TABLE coach_plan (
  id INTEGER PRIMARY KEY CHECK (id = 1),
  summary TEXT NOT NULL,
  progression TEXT NOT NULL,
  start_date TEXT NOT NULL,
  end_date TEXT NOT NULL,
  local_time TEXT NOT NULL,
  created_at_ms INTEGER NOT NULL
);

-- The days of the present plan. The workouts themselves are ordinary routines and schedules.
CREATE TABLE coach_days (
  routine_id TEXT PRIMARY KEY REFERENCES gym_routines(id) ON DELETE CASCADE,
  weekday INTEGER NOT NULL CHECK (weekday BETWEEN 1 AND 7),
  focus TEXT NOT NULL
);

-- Weights for the next workout of a day, taken from a review.
CREATE TABLE coach_weights (
  routine_id TEXT NOT NULL REFERENCES coach_days(routine_id) ON DELETE CASCADE,
  exercise_id TEXT NOT NULL REFERENCES exercises(id) ON DELETE CASCADE,
  weight_g INTEGER NOT NULL CHECK (weight_g BETWEEN 1 AND 1000000),
  PRIMARY KEY (routine_id, exercise_id)
) WITHOUT ROWID;

-- Workouts that began from a day of a coach plan, and other gym workouts with a review.
CREATE TABLE coach_workouts (
  session_id TEXT PRIMARY KEY REFERENCES activity_sessions(id) ON DELETE CASCADE,
  routine_id TEXT REFERENCES gym_routines(id) ON DELETE SET NULL,
  -- JSON of the corrected answer.
  review TEXT,
  reviewed_at_ms INTEGER,
  -- When the person took over its targets.
  applied_at_ms INTEGER,
  CHECK ((review IS NULL) = (reviewed_at_ms IS NULL))
);
