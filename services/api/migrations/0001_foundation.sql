-- Phase 0 tables from docs/DATABASE_SCHEMA.md. The rest arrive with their features.

CREATE TABLE profiles (
  id uuid PRIMARY KEY,
  username text NOT NULL,
  display_name text NOT NULL CHECK (char_length(display_name) BETWEEN 1 AND 50),
  bio text CHECK (char_length(bio) <= 300),
  avatar_object_key text,
  preferred_activities text[] NOT NULL DEFAULT '{}',
  searchable boolean NOT NULL DEFAULT true,
  default_visibility text NOT NULL DEFAULT 'ONLY_ME'
    CHECK (default_visibility IN ('ONLY_ME','FRIENDS','CLOSE_FRIENDS')),
  adult_confirmed_at timestamptz NOT NULL,
  terms_version text NOT NULL,
  terms_accepted_at timestamptz NOT NULL,
  deletion_requested_at timestamptz,
  created_at timestamptz NOT NULL DEFAULT now(),
  updated_at timestamptz NOT NULL DEFAULT now(),
  CHECK (username ~ '^[a-z0-9_.]{3,30}$')
);

CREATE UNIQUE INDEX profiles_username_key ON profiles (username);

CREATE TABLE friendships (
  id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  user_low uuid NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
  user_high uuid NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
  requested_by uuid NOT NULL,
  status text NOT NULL CHECK (status IN ('PENDING','ACCEPTED','DECLINED')),
  responded_at timestamptz,
  created_at timestamptz NOT NULL DEFAULT now(),
  updated_at timestamptz NOT NULL DEFAULT now(),
  UNIQUE (user_low, user_high),
  CHECK (user_low < user_high),
  CHECK (requested_by IN (user_low, user_high))
);

CREATE INDEX friendships_high_idx ON friendships (user_high, status);

CREATE TABLE close_friends (
  owner_id uuid NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
  member_id uuid NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
  created_at timestamptz NOT NULL DEFAULT now(),
  PRIMARY KEY (owner_id, member_id),
  CHECK (owner_id <> member_id)
);

CREATE TABLE blocked_users (
  blocker_id uuid NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
  blocked_id uuid NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
  created_at timestamptz NOT NULL DEFAULT now(),
  PRIMARY KEY (blocker_id, blocked_id),
  CHECK (blocker_id <> blocked_id)
);

CREATE INDEX blocked_users_reverse_idx ON blocked_users (blocked_id);

CREATE TABLE posts (
  id uuid PRIMARY KEY,
  author_id uuid NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
  caption text CHECK (char_length(caption) <= 1000),
  visibility text NOT NULL DEFAULT 'ONLY_ME'
    CHECK (visibility IN ('ONLY_ME','FRIENDS','CLOSE_FRIENDS','SELECTED_GROUP')),
  removed_by_moderation_at timestamptz,
  deleted_at timestamptz,
  published_at timestamptz NOT NULL DEFAULT now(),
  created_at timestamptz NOT NULL DEFAULT now(),
  updated_at timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX posts_feed_idx ON posts (published_at DESC, id DESC) WHERE deleted_at IS NULL;

CREATE INDEX posts_author_idx ON posts (author_id, published_at DESC, id DESC);

CREATE TABLE post_media (
  id uuid PRIMARY KEY,
  owner_id uuid NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
  post_id uuid REFERENCES posts(id) ON DELETE CASCADE,
  object_key text NOT NULL UNIQUE,
  status text NOT NULL CHECK (status IN ('AWAITING_UPLOAD','READY','REJECTED')),
  content_type text NOT NULL CHECK (content_type IN ('image/jpeg','image/webp')),
  byte_size integer CHECK (byte_size > 0),
  width integer CHECK (width > 0),
  height integer CHECK (height > 0),
  position smallint NOT NULL DEFAULT 0,
  created_at timestamptz NOT NULL DEFAULT now(),
  updated_at timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX post_media_post_idx ON post_media (post_id, position);

CREATE INDEX post_media_unused_idx ON post_media (created_at) WHERE post_id IS NULL;

-- The only definition of who may see a post. Every post, media, comment and reaction query uses it.
CREATE FUNCTION can_view_post(viewer uuid, target uuid) RETURNS boolean
LANGUAGE sql STABLE AS $$
  SELECT EXISTS (
    SELECT 1 FROM posts p
    WHERE p.id = target
      AND p.deleted_at IS NULL
      AND p.removed_by_moderation_at IS NULL
      AND (
        p.author_id = viewer
        OR (
          p.visibility IN ('FRIENDS','CLOSE_FRIENDS')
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
