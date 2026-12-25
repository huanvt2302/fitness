-- F01 to F05 and the first part of F15. See docs/DATABASE_SCHEMA.md.

ALTER TABLE profiles ADD COLUMN avatar_version text;
-- The sender took back a request that had been declined. Only the sender's view changes.
ALTER TABLE friendships ADD COLUMN withdrawn_at timestamptz;

CREATE TABLE comments (
  id uuid PRIMARY KEY,
  post_id uuid NOT NULL REFERENCES posts(id) ON DELETE CASCADE,
  author_id uuid NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
  body text NOT NULL CHECK (char_length(body) BETWEEN 1 AND 500),
  removed_by_moderation_at timestamptz,
  created_at timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX comments_post_idx ON comments (post_id, created_at, id);

CREATE TABLE reactions (
  post_id uuid NOT NULL REFERENCES posts(id) ON DELETE CASCADE,
  user_id uuid NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
  kind text NOT NULL CHECK (kind IN ('CHEER','STRONG','FIRE','HEART')),
  created_at timestamptz NOT NULL DEFAULT now(),
  PRIMARY KEY (post_id, user_id)
);

CREATE TABLE hidden_posts (
  user_id uuid NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
  post_id uuid NOT NULL REFERENCES posts(id) ON DELETE CASCADE,
  created_at timestamptz NOT NULL DEFAULT now(),
  PRIMARY KEY (user_id, post_id)
);

-- Target IDs are not foreign keys, so a report survives deletion of its target.
CREATE TABLE content_reports (
  id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  reporter_id uuid REFERENCES profiles(id) ON DELETE SET NULL,
  target_kind text NOT NULL CHECK (target_kind IN ('USER','POST','COMMENT')),
  target_id uuid NOT NULL,
  reason text NOT NULL CHECK (reason IN ('HARASSMENT','SEXUAL','VIOLENCE','SELF_HARM','SPAM','PRIVACY','OTHER')),
  details text CHECK (char_length(details) <= 1000),
  status text NOT NULL DEFAULT 'OPEN' CHECK (status IN ('OPEN','ACTIONED','DISMISSED')),
  resolved_at timestamptz,
  created_at timestamptz NOT NULL DEFAULT now(),
  UNIQUE (reporter_id, target_kind, target_id)
);
CREATE INDEX content_reports_open_idx ON content_reports (created_at) WHERE status = 'OPEN';

-- Work that must happen after a commit, such as deleting stored files.
CREATE TABLE jobs (
  id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  kind text NOT NULL,
  payload jsonb NOT NULL,
  run_after timestamptz NOT NULL DEFAULT now(),
  attempts smallint NOT NULL DEFAULT 0,
  last_error text,
  created_at timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX jobs_due_idx ON jobs (run_after);

-- A code that makes its creator and one other person friends. Only a hash is kept.
CREATE TABLE friend_invites (
  code_hash bytea PRIMARY KEY,
  creator_id uuid NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
  expires_at timestamptz NOT NULL,
  created_at timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX friend_invites_creator_idx ON friend_invites (creator_id);

-- For search by the beginning of a username.
CREATE INDEX profiles_username_prefix_idx ON profiles (username text_pattern_ops);

-- Adds one condition: posts of a person who asked for deletion are gone at once.
CREATE OR REPLACE FUNCTION can_view_post(viewer uuid, target uuid) RETURNS boolean
LANGUAGE sql STABLE AS $$
  SELECT EXISTS (
    SELECT 1 FROM posts p
    WHERE p.id = target
      AND p.deleted_at IS NULL
      AND p.removed_by_moderation_at IS NULL
      AND (
        p.author_id = viewer
        OR (
          EXISTS (SELECT 1 FROM profiles a WHERE a.id = p.author_id AND a.deletion_requested_at IS NULL)
          AND p.visibility IN ('FRIENDS','CLOSE_FRIENDS')
          AND NOT EXISTS (
            SELECT 1 FROM blocked_users b
            WHERE (b.blocker_id = viewer AND b.blocked_id = p.author_id)
               OR (b.blocker_id = p.author_id AND b.blocked_id = viewer))
          AND EXISTS (
            SELECT 1 FROM friendships f
            WHERE f.status = 'ACCEPTED'
              AND f.user_low = LEAST(viewer, p.author_id)
              AND f.user_high = GREATEST(viewer, p.author_id))
          AND (p.visibility = 'FRIENDS' OR EXISTS (
            SELECT 1 FROM close_friends c
            WHERE c.owner_id = p.author_id AND c.member_id = viewer))
        )
      )
  );
$$;

-- True when either person has blocked the other.
CREATE FUNCTION is_blocked(a uuid, b uuid) RETURNS boolean
LANGUAGE sql STABLE AS $$
  SELECT EXISTS (
    SELECT 1 FROM blocked_users
    WHERE (blocker_id = a AND blocked_id = b) OR (blocker_id = b AND blocked_id = a)
  );
$$;
