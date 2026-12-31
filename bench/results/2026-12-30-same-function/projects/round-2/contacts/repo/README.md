# importer

Cleans contact lists exported from spreadsheets before they are imported.

## House rules

- A row that is rejected has no effect on any other row.
- Rows are compared only after they have been tidied.
- The order of the input is kept.
- The input rows are never modified.

Tests: `python3 -m unittest discover -s tests -t .`
