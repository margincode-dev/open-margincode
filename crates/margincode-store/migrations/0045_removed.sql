-- A record a person removed for good. Its words are gone from every table
-- (`PgStore::remove_record`); the row stays, so that what it replaced stays replaced and reading
-- the source it came from again does not bring it back.
ALTER TABLE records ADD COLUMN removed_at timestamptz;
ALTER TABLE records ADD COLUMN removed_by text;
