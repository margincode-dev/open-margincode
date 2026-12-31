# register

Age-band tables from a parish population register.

## House rules

- Whoever a table leaves out is left out of every one of its columns, whatever else is or is not known about them.
- Ages are completed years on the reference date, never on today's date.
- People born after the reference date are not counted.
- A blank field in the export means the value is not known.

Tests: `python3 -m unittest discover -s tests -t .`
