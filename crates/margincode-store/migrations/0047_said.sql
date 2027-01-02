-- What a person typed to an agent and a record quotes, word for word: set by the daemon when the
-- record's quote stood in a message it heard (`margincode_daemon::heard`), never by the writer.
ALTER TABLE records ADD COLUMN said text;
