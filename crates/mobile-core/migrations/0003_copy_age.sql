-- Copies of what others shared end 7 days after the server last confirmed access (C16).
-- Their age is measured by this counter, because a person can set the clock of the phone back.
CREATE TABLE copy_clock (
  id INTEGER PRIMARY KEY CHECK (id = 1),
  age_ms INTEGER NOT NULL,
  -- The two clocks of the phone when the counter was read last.
  wall_ms INTEGER NOT NULL,
  mono_ms INTEGER NOT NULL
);

-- A saved picture without a row here is deleted.
CREATE TABLE saved_pictures (
  name TEXT PRIMARY KEY,
  confirmed_age_ms INTEGER NOT NULL,
  own INTEGER NOT NULL CHECK (own IN (0, 1))
);

-- Only for the feed. Without a value nothing is known, so the posts of others are deleted.
ALTER TABLE social_cache ADD COLUMN confirmed_age_ms INTEGER;
