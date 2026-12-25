-- Tables of Phase 6 (specs/phase-6-design.md).

-- With a group, the audience is that group and `visibility` stays ONLY_ME. A version of the app that does not
-- know groups would then send a private post, and not one for too many people.
ALTER TABLE pending_uploads ADD COLUMN group_id TEXT;

-- One's own posts for the journey. A copy of what the server has, deleted at sign-out.
CREATE TABLE own_posts (
  post_id TEXT PRIMARY KEY,
  media_id TEXT NOT NULL,
  width INTEGER NOT NULL,
  height INTEGER NOT NULL,
  published_at_ms INTEGER NOT NULL,
  -- In the zone that the phone had when the copy was made.
  local_date TEXT NOT NULL
);
CREATE INDEX own_posts_by_date ON own_posts (local_date);

-- No row means: the widget shows nothing about the person.
CREATE TABLE widget_settings (
  id INTEGER PRIMARY KEY CHECK (id = 1),
  show_week INTEGER NOT NULL CHECK (show_week IN (0,1)),
  show_plan INTEGER NOT NULL CHECK (show_plan IN (0,1))
);
