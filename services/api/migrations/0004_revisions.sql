-- Counts the changes of a post or profile. A change names the revision that it was based on, so a request that
-- was slow on its way, or a screen that is out of date, cannot undo a newer choice.
ALTER TABLE posts ADD COLUMN revision integer NOT NULL DEFAULT 1;
ALTER TABLE profiles ADD COLUMN revision integer NOT NULL DEFAULT 1;
