-- Two counters for each post and profile. A change of the words names the revision that it was based on, so that it
-- cannot replace newer words. A change of who can see or find something may always make that narrower. Only a wider
-- choice has to name the current privacy revision, so that a late one cannot undo a newer choice.
ALTER TABLE posts
  ADD COLUMN words_revision integer NOT NULL DEFAULT 1,
  ADD COLUMN privacy_revision integer NOT NULL DEFAULT 1;
ALTER TABLE profiles
  ADD COLUMN words_revision integer NOT NULL DEFAULT 1,
  ADD COLUMN privacy_revision integer NOT NULL DEFAULT 1;
