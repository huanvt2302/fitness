-- What the person told about themselves (specs/024-personalization). Everything is optional and stays on the phone.
CREATE TABLE personal_profile (
  id INTEGER PRIMARY KEY CHECK (id = 1),
  -- The age is not stored, because it changes.
  birth_year INTEGER,
  height_cm INTEGER CHECK (height_cm BETWEEN 120 AND 230),
  weight_g INTEGER CHECK (weight_g BETWEEN 30000 AND 300000),
  level TEXT,
  -- JSON lists of names. The first goal is the main one.
  goals TEXT NOT NULL,
  muscles TEXT NOT NULL,
  activities TEXT NOT NULL,
  equipment TEXT,
  minutes INTEGER CHECK (minutes BETWEEN 20 AND 120),
  -- Bit 0 is Monday.
  weekday_mask INTEGER NOT NULL CHECK (weekday_mask BETWEEN 0 AND 126),
  workout_time TEXT,
  reminder_minutes INTEGER CHECK (reminder_minutes BETWEEN 0 AND 1440),
  -- Where to go on. NULL: the steps were never opened.
  step TEXT,
  is_finished INTEGER NOT NULL CHECK (is_finished IN (0,1)),
  updated_at_ms INTEGER NOT NULL
);

INSERT INTO personal_profile
SELECT 1, NULL, height_cm, weight_g, level, json_array(goal), '[]', '[]', equipment, minutes, weekday_mask,
  NULL, 30, NULL, 0, updated_at_ms
FROM coach_profile;

DROP TABLE coach_profile;
