-- F18 to F20 and the list of notifications. See specs/phase-6-design.md.

CREATE TABLE groups (
  id uuid PRIMARY KEY,
  owner_id uuid NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
  -- NULL after the operator removed the name.
  name text CHECK (char_length(name) BETWEEN 1 AND 50),
  created_at timestamptz NOT NULL DEFAULT now(),
  updated_at timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX groups_owner_idx ON groups (owner_id);

-- The owner is a member too. DECLINED looks like INVITED to the owner.
CREATE TABLE group_members (
  group_id uuid NOT NULL REFERENCES groups(id) ON DELETE CASCADE,
  user_id uuid NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
  status text NOT NULL CHECK (status IN ('INVITED','DECLINED','JOINED')),
  -- The owner took back an invitation that had been declined.
  withdrawn_at timestamptz,
  created_at timestamptz NOT NULL DEFAULT now(),
  joined_at timestamptz,
  PRIMARY KEY (group_id, user_id),
  CHECK ((status = 'JOINED') = (joined_at IS NOT NULL)),
  CHECK (withdrawn_at IS NULL OR status = 'DECLINED')
);
CREATE INDEX group_members_user_idx ON group_members (user_id, status);

-- Not a foreign key: a post stays bound to its group after the group is gone, so that it can never be opened to
-- other people together with comments that were written for the group.
ALTER TABLE posts ADD COLUMN group_id uuid;
ALTER TABLE posts ADD CONSTRAINT posts_group_check CHECK (
  CASE WHEN group_id IS NULL THEN visibility <> 'SELECTED_GROUP'
       ELSE visibility IN ('ONLY_ME','SELECTED_GROUP') END);
CREATE INDEX posts_group_idx ON posts (group_id, published_at DESC, id DESC) WHERE group_id IS NOT NULL;

CREATE TABLE challenges (
  id uuid PRIMARY KEY,
  group_id uuid NOT NULL REFERENCES groups(id) ON DELETE CASCADE,
  creator_id uuid NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
  title text NOT NULL CHECK (char_length(title) BETWEEN 1 AND 60),
  kind text NOT NULL CHECK (kind IN ('WORKOUTS','ACTIVE_MINUTES','RUN_DISTANCE')),
  target integer NOT NULL CHECK (target > 0),
  start_date date NOT NULL,
  end_date date NOT NULL,
  created_at timestamptz NOT NULL DEFAULT now(),
  CHECK (end_date BETWEEN start_date AND start_date + 91)
);
CREATE INDEX challenges_group_idx ON challenges (group_id, end_date);

-- One number that a person chose to share after a preview. The only value about activity on the server.
CREATE TABLE challenge_numbers (
  challenge_id uuid NOT NULL REFERENCES challenges(id) ON DELETE CASCADE,
  user_id uuid NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
  value integer NOT NULL CHECK (value BETWEEN 0 AND 10000000),
  shared_at timestamptz NOT NULL DEFAULT now(),
  PRIMARY KEY (challenge_id, user_id)
);

CREATE TABLE group_events (
  id uuid PRIMARY KEY,
  group_id uuid NOT NULL REFERENCES groups(id) ON DELETE CASCADE,
  creator_id uuid NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
  title text NOT NULL CHECK (char_length(title) BETWEEN 1 AND 60),
  place text CHECK (char_length(place) BETWEEN 1 AND 100),
  note text CHECK (char_length(note) BETWEEN 1 AND 300),
  starts_at timestamptz NOT NULL,
  created_at timestamptz NOT NULL DEFAULT now(),
  updated_at timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX group_events_group_idx ON group_events (group_id, starts_at);

CREATE TABLE event_answers (
  event_id uuid NOT NULL REFERENCES group_events(id) ON DELETE CASCADE,
  user_id uuid NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
  answer text NOT NULL CHECK (answer IN ('GOING','MAYBE','NOT_GOING')),
  answered_at timestamptz NOT NULL DEFAULT now(),
  PRIMARY KEY (event_id, user_id)
);

-- Holds IDs only. Names and titles are read, and access is checked, each time the list is shown.
CREATE TABLE notifications (
  id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  recipient_id uuid NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
  actor_id uuid NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
  kind text NOT NULL CHECK (kind IN ('FRIEND_REQUEST','FRIEND_ACCEPTED','POST_COMMENT','POST_REACTION',
    'GROUP_INVITE','GROUP_JOINED','GROUP_OWNER','GROUP_POST','CHALLENGE_NEW','EVENT_NEW','EVENT_CHANGED',
    'EVENT_CANCELLED')),
  -- By kind: the actor, a post, a group, a challenge or an event.
  target_id uuid NOT NULL,
  created_at timestamptz NOT NULL DEFAULT now(),
  UNIQUE (recipient_id, kind, actor_id, target_id),
  CHECK (recipient_id <> actor_id)
);
CREATE INDEX notifications_recipient_idx ON notifications (recipient_id, created_at DESC, id DESC);
ALTER TABLE profiles ADD COLUMN notifications_seen_at timestamptz NOT NULL DEFAULT now();

ALTER TABLE content_reports DROP CONSTRAINT content_reports_target_kind_check;
ALTER TABLE content_reports ADD CONSTRAINT content_reports_target_kind_check
  CHECK (target_kind IN ('USER','POST','COMMENT','GROUP','CHALLENGE','EVENT'));

CREATE FUNCTION is_group_member(in_group uuid, person uuid) RETURNS boolean
LANGUAGE sql STABLE AS $$
  SELECT EXISTS (
    SELECT 1 FROM group_members m JOIN profiles u ON u.id = m.user_id
    WHERE m.group_id = in_group AND m.user_id = person AND m.status = 'JOINED'
      AND u.deletion_requested_at IS NULL);
$$;

-- For everything that a member made in a group: posts, challenges, events, numbers and answers.
CREATE FUNCTION can_view_in_group(viewer uuid, in_group uuid, maker uuid) RETURNS boolean
LANGUAGE sql STABLE AS $$
  SELECT is_group_member(in_group, viewer) AND is_group_member(in_group, maker) AND NOT is_blocked(viewer, maker);
$$;

-- Adds the audience SELECTED_GROUP. The rest is unchanged.
CREATE OR REPLACE FUNCTION can_view_post(viewer uuid, target uuid) RETURNS boolean
LANGUAGE sql STABLE AS $$
  SELECT EXISTS (
    SELECT 1 FROM posts p
    WHERE p.id = target
      AND p.deleted_at IS NULL
      AND p.removed_by_moderation_at IS NULL
      AND (
        p.author_id = viewer
        OR (p.visibility = 'SELECTED_GROUP' AND can_view_in_group(viewer, p.group_id, p.author_id))
        OR (
          EXISTS (SELECT 1 FROM profiles a WHERE a.id = p.author_id AND a.deletion_requested_at IS NULL)
          AND p.visibility IN ('FRIENDS','CLOSE_FRIENDS')
          AND NOT is_blocked(viewer, p.author_id)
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

-- A notification is shown only while its reason is still true and visible.
CREATE FUNCTION can_view_notification(n notifications) RETURNS boolean
LANGUAGE sql STABLE AS $$
  SELECT NOT is_blocked(n.recipient_id, n.actor_id)
    AND EXISTS (SELECT 1 FROM profiles a WHERE a.id = n.actor_id AND a.deletion_requested_at IS NULL)
    AND CASE n.kind
      WHEN 'FRIEND_REQUEST' THEN EXISTS (
        SELECT 1 FROM friendships f WHERE f.status = 'PENDING' AND f.requested_by = n.actor_id
          AND f.user_low = LEAST(n.recipient_id, n.actor_id) AND f.user_high = GREATEST(n.recipient_id, n.actor_id))
      WHEN 'FRIEND_ACCEPTED' THEN EXISTS (
        SELECT 1 FROM friendships f WHERE f.status = 'ACCEPTED'
          AND f.user_low = LEAST(n.recipient_id, n.actor_id) AND f.user_high = GREATEST(n.recipient_id, n.actor_id))
      WHEN 'POST_COMMENT' THEN can_view_post(n.recipient_id, n.target_id) AND EXISTS (
        SELECT 1 FROM comments c JOIN posts p ON p.id = c.post_id
        WHERE c.post_id = n.target_id AND c.author_id = n.actor_id AND c.removed_by_moderation_at IS NULL
          AND (p.group_id IS NULL OR is_group_member(p.group_id, n.actor_id)))
      WHEN 'POST_REACTION' THEN can_view_post(n.recipient_id, n.target_id) AND EXISTS (
        SELECT 1 FROM reactions r JOIN posts p ON p.id = r.post_id
        WHERE r.post_id = n.target_id AND r.user_id = n.actor_id
          AND (p.group_id IS NULL OR is_group_member(p.group_id, n.actor_id)))
      WHEN 'GROUP_INVITE' THEN EXISTS (
        SELECT 1 FROM group_members m WHERE m.group_id = n.target_id AND m.user_id = n.recipient_id
          AND m.status = 'INVITED')
      WHEN 'GROUP_JOINED' THEN can_view_in_group(n.recipient_id, n.target_id, n.actor_id)
      WHEN 'GROUP_OWNER' THEN EXISTS (
        SELECT 1 FROM groups g WHERE g.id = n.target_id AND g.owner_id = n.recipient_id)
      WHEN 'GROUP_POST' THEN EXISTS (
        SELECT 1 FROM posts p WHERE p.group_id = n.target_id AND p.author_id = n.actor_id
          AND can_view_post(n.recipient_id, p.id))
      WHEN 'CHALLENGE_NEW' THEN EXISTS (
        SELECT 1 FROM challenges c WHERE c.id = n.target_id
          AND can_view_in_group(n.recipient_id, c.group_id, c.creator_id))
      WHEN 'EVENT_CANCELLED' THEN is_group_member(n.target_id, n.recipient_id)
      ELSE EXISTS (
        SELECT 1 FROM group_events e WHERE e.id = n.target_id
          AND can_view_in_group(n.recipient_id, e.group_id, e.creator_id))
    END;
$$;
