-- A paused profile takes no work and holds no reserve window: routing leaves it out, as an item's
-- `prefer` too. Its tasks, records and name stay as they are.
ALTER TABLE agent_profiles ADD COLUMN paused boolean NOT NULL DEFAULT false;
