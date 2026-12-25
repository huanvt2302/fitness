-- Health Connect (F10, F11). Imported sessions stay in activity_sessions; this table remembers where they came from.
CREATE TABLE imported_new (
  external_id TEXT PRIMARY KEY,
  record_type TEXT NOT NULL CHECK (record_type = 'EXERCISE'),
  source_package TEXT NOT NULL,
  source_name TEXT,
  source_device TEXT,
  source_device_kind TEXT CHECK (source_device_kind IN ('WATCH','PHONE','OTHER')),
  -- NULL: the person deleted the session here, so a later import must not bring it back.
  session_id TEXT UNIQUE REFERENCES activity_sessions(id) ON DELETE SET NULL,
  start_ms INTEGER NOT NULL,
  end_ms INTEGER NOT NULL,
  external_modified_ms INTEGER NOT NULL,
  imported_at_ms INTEGER NOT NULL,
  -- Set when the source deleted a session that has the person's notes.
  removed_at_source_ms INTEGER
);
INSERT INTO imported_new (external_id, record_type, source_package, source_device, session_id, start_ms, end_ms,
    external_modified_ms, imported_at_ms)
  SELECT external_id, record_type, source_package, source_device, session_id, start_ms, end_ms,
    external_modified_ms, imported_at_ms
  FROM imported_health_records WHERE record_type = 'EXERCISE' AND session_id IS NOT NULL;
DROP TABLE imported_health_records;
ALTER TABLE imported_new RENAME TO imported_health_records;
CREATE INDEX imported_by_time ON imported_health_records (record_type, start_ms);

-- One row for each account. The permission belongs to the phone, the connection to the account.
CREATE TABLE health_connection (
  id INTEGER PRIMARY KEY CHECK (id = 1),
  connected INTEGER NOT NULL DEFAULT 0 CHECK (connected IN (0,1)),
  -- Data types allowed at the last complete reading of sessions, sorted and joined with commas.
  read_types TEXT NOT NULL DEFAULT '',
  changes_token TEXT,
  last_attempt_ms INTEGER,
  last_success_ms INTEGER,
  last_failed INTEGER NOT NULL DEFAULT 0 CHECK (last_failed IN (0,1))
);
-- Without read_types and token, the next import reads all 30 days again and matches by external ID.
INSERT INTO health_connection (id, connected, last_success_ms)
  SELECT 1, MAX(last_success_ms) IS NOT NULL, MAX(last_success_ms) FROM health_sync_state;
DROP TABLE health_sync_state;

CREATE TABLE daily_steps (
  local_date TEXT PRIMARY KEY,
  steps INTEGER NOT NULL CHECK (steps >= 0),
  updated_at_ms INTEGER NOT NULL
);
