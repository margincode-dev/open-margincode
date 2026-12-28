-- A draft is a note av wrote from an agent's closing words when no record explained its
-- changes: unchecked until a verdict confirms it, and it explains nothing.
ALTER TABLE records ADD COLUMN draft boolean NOT NULL DEFAULT false;
