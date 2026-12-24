-- Files that moved on main. A record keeps the path it was written with; reading a file finds the
-- records of its former paths through these rows.
CREATE TABLE file_moves (
    repo      text NOT NULL,
    new_path  text NOT NULL,
    old_path  text NOT NULL,
    change_id text NOT NULL,
    moved_at  timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (repo, new_path, old_path, change_id)
);
