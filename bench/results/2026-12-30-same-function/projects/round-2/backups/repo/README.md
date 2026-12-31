# backups

Rotation for backup files named `label-YYYYMMDDTHHMM.tar.gz`.

## House rules

- When in doubt, keep the file: deleting a backup cannot be undone.
- Each label is rotated on its own.
- A pinned or otherwise protected backup is kept on top of the normal retention, which is worked out
  among the other backups: a protected backup never fills a retention slot.
- Files that are not backups are never listed for deletion.

Tests: `python3 -m unittest discover -s tests -t .`
