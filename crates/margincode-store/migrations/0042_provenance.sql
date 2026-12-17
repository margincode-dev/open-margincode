-- How a record was written (`source`: cli, mcp, hook, import:<name>; null when the daemon
-- cannot tell) and what outside content its writing session had read by then (`outside`: the
-- kinds web, mcp, download; empty when none was reported; null when unknown). Recorded from
-- migration 0042 on: older records have null in both.
ALTER TABLE records ADD COLUMN source text;
ALTER TABLE records ADD COLUMN outside text[];

-- What outside content a session read, as its hooks report it: the kinds, the names of other
-- MCP tools it called, and when the first and the last report came. Never a URL, a query, an
-- argument or any content.
ALTER TABLE agent_sessions ADD COLUMN outside_kinds text[];
ALTER TABLE agent_sessions ADD COLUMN outside_tools text[];
ALTER TABLE agent_sessions ADD COLUMN outside_first timestamptz;
ALTER TABLE agent_sessions ADD COLUMN outside_last timestamptz;
-- The session's start hook said av's outside hook is installed beside it (written by an `av`
-- that installs both): only then can "nothing reported" mean nothing was read.
ALTER TABLE agent_sessions ADD COLUMN outside_hook boolean NOT NULL DEFAULT false;
