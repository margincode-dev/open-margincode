-- The newest event of one kind per check (`check:changed`, read on every settings read and
-- `av validate`) without reading through a repository's whole feed.
CREATE INDEX events_repo_kind_id ON events (repo, kind, id);
