-- Guided workout and quick log (specs/030-guided-workout). NULL: a detailed workout, and everything before.
ALTER TABLE activity_sessions ADD COLUMN session_type TEXT
  CHECK (session_type IN ('GUIDED_WORKOUT','QUICK_LOG'));

-- The exercise on the screen of an open guided workout.
ALTER TABLE open_timers ADD COLUMN current_exercise_id TEXT REFERENCES workout_exercises(id) ON DELETE SET NULL;

-- SQLite cannot remove NOT NULL from a column, so the table is made again. Without repetitions a set was done,
-- and nobody said how many.
CREATE TABLE new_workout_sets (
  id TEXT PRIMARY KEY,
  workout_exercise_id TEXT NOT NULL REFERENCES workout_exercises(id) ON DELETE CASCADE,
  position INTEGER NOT NULL,
  reps INTEGER CHECK (reps BETWEEN 1 AND 1000),
  weight_g INTEGER CHECK (weight_g BETWEEN 1 AND 1000000),
  completed_at_ms INTEGER NOT NULL,
  UNIQUE (workout_exercise_id, position),
  CHECK (weight_g IS NULL OR reps IS NOT NULL)
);
INSERT INTO new_workout_sets (id, workout_exercise_id, position, reps, weight_g, completed_at_ms)
  SELECT id, workout_exercise_id, position, reps, weight_g, completed_at_ms FROM workout_sets;
DROP TABLE workout_sets;
ALTER TABLE new_workout_sets RENAME TO workout_sets;

-- What a quick log names. No row: not told.
CREATE TABLE session_muscles (
  session_id TEXT NOT NULL REFERENCES activity_sessions(id) ON DELETE CASCADE,
  muscle_group TEXT NOT NULL
    CHECK (muscle_group IN ('CHEST','BACK','LEGS','SHOULDERS','ARMS','CORE','FULL_BODY')),
  PRIMARY KEY (session_id, muscle_group)
) WITHOUT ROWID;

-- Never uploaded. In the database, so that it always leaves together with its workout.
CREATE TABLE workout_photos (
  session_id TEXT PRIMARY KEY REFERENCES activity_sessions(id) ON DELETE CASCADE,
  id TEXT NOT NULL UNIQUE,
  width INTEGER NOT NULL CHECK (width > 0),
  height INTEGER NOT NULL CHECK (height > 0),
  jpeg BLOB NOT NULL
);
