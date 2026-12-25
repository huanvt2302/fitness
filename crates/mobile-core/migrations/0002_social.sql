-- Posts waiting for a connection. The picture is a file in the app's private folder.
CREATE TABLE pending_uploads (
  post_id TEXT PRIMARY KEY,
  media_id TEXT NOT NULL UNIQUE,
  local_file TEXT NOT NULL,
  caption TEXT,
  visibility TEXT NOT NULL CHECK (visibility IN ('ONLY_ME','FRIENDS','CLOSE_FRIENDS')),
  state TEXT NOT NULL CHECK (state IN ('WAITING','UPLOADING','FAILED')),
  attempts INTEGER NOT NULL DEFAULT 0,
  next_attempt_ms INTEGER,
  last_error_key TEXT,
  created_at_ms INTEGER NOT NULL
);

-- The last feed page and own profile, for showing while offline. Deleted at sign-out.
CREATE TABLE social_cache (
  key TEXT PRIMARY KEY,
  value_json TEXT NOT NULL,
  saved_at_ms INTEGER NOT NULL
);
