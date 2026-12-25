-- Part of the active time without a usable position. gap_ms stays the time in which nothing was recorded.
ALTER TABLE running_sessions ADD COLUMN no_signal_ms INTEGER NOT NULL DEFAULT 0 CHECK (no_signal_ms >= 0);
-- Set when the person deleted the route and kept the run.
ALTER TABLE running_sessions ADD COLUMN route_deleted_at_ms INTEGER;

-- Measured while recording, so they stay when the route is deleted.
CREATE TABLE run_splits (
  session_id TEXT NOT NULL REFERENCES running_sessions(session_id) ON DELETE CASCADE,
  position INTEGER NOT NULL CHECK (position >= 1),
  distance_m REAL NOT NULL CHECK (distance_m > 0 AND distance_m <= 1000),
  active_ms INTEGER NOT NULL CHECK (active_ms >= 0),
  pace_s_per_km INTEGER CHECK (pace_s_per_km > 0),
  has_gap INTEGER NOT NULL CHECK (has_gap IN (0,1)),
  PRIMARY KEY (session_id, position)
) WITHOUT ROWID;

-- The trial kept the last position of a finished run in its saved state.
UPDATE running_sessions SET recorder_state = json_remove(recorder_state, '$.anchor')
WHERE json_valid(recorder_state)
  AND session_id IN (SELECT id FROM activity_sessions WHERE status = 'COMPLETED');
