-- A record the write screen (`margincode_core::screen`) held for a person: shown to no other
-- agent until a person releases it. Held while `held_reason` is set and `released_at` is null.
ALTER TABLE records ADD COLUMN held_reason text;
ALTER TABLE records ADD COLUMN released_at timestamptz;
ALTER TABLE records ADD COLUMN released_by text;
