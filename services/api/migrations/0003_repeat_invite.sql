-- The person who used a code may enter it again until it expires, because the first answer can be lost.
ALTER TABLE friend_invites ADD COLUMN used_by uuid REFERENCES profiles(id) ON DELETE CASCADE;
