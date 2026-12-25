-- Tables of Phase 2 (specs/phase-2-design.md).

-- With schedule_id: the planned workout that this session fulfils, by its original date.
ALTER TABLE activity_sessions ADD COLUMN occurrence_date TEXT;
CREATE INDEX activity_by_schedule ON activity_sessions (schedule_id, occurrence_date)
  WHERE schedule_id IS NOT NULL;

-- The clock of an open timer or gym workout. Deleted when the session is finished.
CREATE TABLE open_timers (
  session_id TEXT PRIMARY KEY REFERENCES activity_sessions(id) ON DELETE CASCADE,
  running INTEGER NOT NULL CHECK (running IN (0,1)),
  active_ms INTEGER NOT NULL CHECK (active_ms >= 0),
  paused_ms INTEGER NOT NULL CHECK (paused_ms >= 0),
  -- Both clocks of the phone when the current stretch began.
  since_wall_ms INTEGER NOT NULL,
  since_mono_ms INTEGER NOT NULL,
  -- Android's boot counter at that moment, -1 when unknown. Another value means that the phone restarted.
  since_boot INTEGER NOT NULL,
  uncertain INTEGER NOT NULL DEFAULT 0 CHECK (uncertain IN (0,1)),
  rest_ends_ms INTEGER
);

-- The name of a built-in exercise is a key, which the interface translates.
CREATE TABLE exercises (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 80),
  muscle_group TEXT NOT NULL
    CHECK (muscle_group IN ('CHEST','BACK','LEGS','SHOULDERS','ARMS','CORE','FULL_BODY')),
  is_custom INTEGER NOT NULL CHECK (is_custom IN (0,1)),
  archived_at_ms INTEGER,
  created_at_ms INTEGER NOT NULL,
  updated_at_ms INTEGER NOT NULL
);

CREATE TABLE gym_routine_exercises (
  id TEXT PRIMARY KEY,
  routine_id TEXT NOT NULL REFERENCES gym_routines(id) ON DELETE CASCADE,
  exercise_id TEXT NOT NULL REFERENCES exercises(id) ON DELETE RESTRICT,
  position INTEGER NOT NULL,
  target_sets INTEGER CHECK (target_sets BETWEEN 1 AND 20),
  target_reps INTEGER CHECK (target_reps BETWEEN 1 AND 1000),
  rest_seconds INTEGER CHECK (rest_seconds BETWEEN 0 AND 900),
  UNIQUE (routine_id, position)
);

-- Targets are copied from the routine, so changing the routine does not change history.
CREATE TABLE workout_exercises (
  id TEXT PRIMARY KEY,
  session_id TEXT NOT NULL REFERENCES activity_sessions(id) ON DELETE CASCADE,
  exercise_id TEXT NOT NULL REFERENCES exercises(id) ON DELETE RESTRICT,
  position INTEGER NOT NULL,
  target_sets INTEGER CHECK (target_sets BETWEEN 1 AND 20),
  target_reps INTEGER CHECK (target_reps BETWEEN 1 AND 1000),
  rest_seconds INTEGER CHECK (rest_seconds BETWEEN 0 AND 900),
  UNIQUE (session_id, position)
);
CREATE INDEX workout_exercises_by_exercise ON workout_exercises (exercise_id);

-- Only sets that were done. No weight means that none was entered, for example with one's own body weight.
CREATE TABLE workout_sets (
  id TEXT PRIMARY KEY,
  workout_exercise_id TEXT NOT NULL REFERENCES workout_exercises(id) ON DELETE CASCADE,
  position INTEGER NOT NULL,
  reps INTEGER NOT NULL CHECK (reps BETWEEN 1 AND 1000),
  weight_g INTEGER CHECK (weight_g BETWEEN 1 AND 1000000),
  completed_at_ms INTEGER NOT NULL,
  UNIQUE (workout_exercise_id, position)
);

-- Planned workouts that the person marked as done without a record.
CREATE TABLE occurrences_done (
  schedule_id TEXT NOT NULL REFERENCES workout_schedules(id) ON DELETE CASCADE,
  original_date TEXT NOT NULL,
  done_at_ms INTEGER NOT NULL,
  PRIMARY KEY (schedule_id, original_date)
);

-- No row means: on, without quiet hours.
CREATE TABLE reminder_settings (
  id INTEGER PRIMARY KEY CHECK (id = 1),
  enabled INTEGER NOT NULL CHECK (enabled IN (0,1)),
  quiet_from TEXT,
  quiet_until TEXT,
  CHECK ((quiet_from IS NULL) = (quiet_until IS NULL))
);

-- One row for each period with the same target. Both dates are inclusive: a Monday and a Sunday.
CREATE TABLE fitness_goals (
  id TEXT PRIMARY KEY,
  kind TEXT NOT NULL CHECK (kind IN ('WEEKLY_WORKOUTS','WEEKLY_MINUTES','WEEKLY_RUN_DISTANCE')),
  target INTEGER NOT NULL CHECK (target > 0),
  paused INTEGER NOT NULL CHECK (paused IN (0,1)),
  effective_from TEXT NOT NULL,
  effective_to TEXT,
  created_at_ms INTEGER NOT NULL,
  CHECK (effective_to IS NULL OR effective_to > effective_from)
);
CREATE UNIQUE INDEX one_current_goal ON fitness_goals (kind) WHERE effective_to IS NULL;

CREATE TABLE habits (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 80),
  days_per_week INTEGER NOT NULL CHECK (days_per_week BETWEEN 1 AND 7),
  archived_at_ms INTEGER,
  created_at_ms INTEGER NOT NULL,
  updated_at_ms INTEGER NOT NULL
);

CREATE TABLE habit_days (
  habit_id TEXT NOT NULL REFERENCES habits(id) ON DELETE CASCADE,
  local_date TEXT NOT NULL,
  PRIMARY KEY (habit_id, local_date)
) WITHOUT ROWID;

INSERT INTO exercises (id, name, muscle_group, is_custom, created_at_ms, updated_at_ms) VALUES
  ('00000000-0000-4000-8000-000000000001', 'barbell-bench-press', 'CHEST', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000002', 'dumbbell-bench-press', 'CHEST', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000003', 'incline-dumbbell-press', 'CHEST', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000004', 'chest-fly', 'CHEST', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000005', 'push-up', 'CHEST', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000006', 'chest-dip', 'CHEST', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000007', 'pull-up', 'BACK', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000008', 'chin-up', 'BACK', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000009', 'lat-pulldown', 'BACK', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000010', 'seated-cable-row', 'BACK', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000011', 'barbell-row', 'BACK', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000012', 'one-arm-dumbbell-row', 'BACK', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000013', 'back-extension', 'BACK', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000014', 'back-squat', 'LEGS', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000015', 'front-squat', 'LEGS', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000016', 'goblet-squat', 'LEGS', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000017', 'bodyweight-squat', 'LEGS', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000018', 'leg-press', 'LEGS', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000019', 'lunge', 'LEGS', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000020', 'romanian-deadlift', 'LEGS', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000021', 'leg-extension', 'LEGS', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000022', 'leg-curl', 'LEGS', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000023', 'hip-thrust', 'LEGS', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000024', 'calf-raise', 'LEGS', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000025', 'overhead-press', 'SHOULDERS', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000026', 'dumbbell-shoulder-press', 'SHOULDERS', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000027', 'lateral-raise', 'SHOULDERS', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000028', 'front-raise', 'SHOULDERS', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000029', 'rear-delt-fly', 'SHOULDERS', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000030', 'face-pull', 'SHOULDERS', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000031', 'barbell-curl', 'ARMS', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000032', 'dumbbell-curl', 'ARMS', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000033', 'hammer-curl', 'ARMS', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000034', 'triceps-pushdown', 'ARMS', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000035', 'overhead-triceps-extension', 'ARMS', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000036', 'crunch', 'CORE', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000037', 'hanging-leg-raise', 'CORE', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000038', 'russian-twist', 'CORE', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000039', 'deadlift', 'FULL_BODY', 0, 0, 0),
  ('00000000-0000-4000-8000-000000000040', 'kettlebell-swing', 'FULL_BODY', 0, 0, 0);
