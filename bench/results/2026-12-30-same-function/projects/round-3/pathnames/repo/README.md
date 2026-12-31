# tidy

Cleans file names before files are copied to a shared drive.

## House rules

- Cleaned stems contain only `a-z`, `0-9` and single hyphens, never at either end.
- Any length limit is measured on the cleaned stem, as it will appear on the drive.
- Dot files are never renamed.
- A stem that cleans to nothing becomes `untitled`.

Tests: `python3 -m unittest discover -s tests -t .`
