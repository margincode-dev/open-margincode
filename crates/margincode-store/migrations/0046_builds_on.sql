-- The task whose version this task was put on (`av sync --onto`): it merges first.
ALTER TABLE tasks ADD COLUMN builds_on uuid REFERENCES tasks (id) ON DELETE SET NULL;
