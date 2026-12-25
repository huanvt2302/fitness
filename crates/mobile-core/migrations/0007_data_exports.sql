-- When the person last saved a file with all records (Phase 5). No row: never.
CREATE TABLE data_exports (
  id INTEGER PRIMARY KEY CHECK (id = 1),
  saved_at_ms INTEGER NOT NULL
);

-- 1: this row came from a file, and Health Connect on this phone has not delivered it yet.
ALTER TABLE imported_health_records ADD COLUMN restored INTEGER NOT NULL DEFAULT 0 CHECK (restored IN (0,1));
