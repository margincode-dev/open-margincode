-- Which agent tool and model a hook or MCP session came from, and which records the pre-read
-- hook (`records/at`) showed in it. Metadata only: names, ids and a path, never text.
CREATE TABLE agent_sessions (
    task_id    uuid NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
    session    text NOT NULL,
    tool       text,
    model      text,
    first_seen timestamptz NOT NULL DEFAULT now(),
    last_seen  timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (task_id, session)
);
CREATE INDEX agent_sessions_last_seen ON agent_sessions (last_seen);

CREATE TABLE record_shows (
    task_id   uuid NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
    session   text NOT NULL,
    record_id uuid NOT NULL REFERENCES records(id) ON DELETE CASCADE,
    path      text NOT NULL,
    shown_at  timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (task_id, session, record_id)
);
CREATE INDEX record_shows_record ON record_shows (record_id);
