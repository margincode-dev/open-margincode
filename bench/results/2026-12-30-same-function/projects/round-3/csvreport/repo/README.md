# csvreport

Prints a CSV export as a fixed-width table for the workshop noticeboard.

## House rules

- Every cell takes exactly its column's width, so the separators line up.
- Lines carry no trailing spaces.
- How a value is laid out depends on what it is (number or text), even when it does not fit.
- Column widths are decided once for the whole report; a row never widens its column.

Tests: `python3 -m unittest discover -s tests -t .`
