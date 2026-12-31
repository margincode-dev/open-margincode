# billing

Invoices for a small workshop: lines, payments, credit notes and statements. Money is in whole cents.

## House rules

- Anything that reduces what a customer owes (payments, credit notes) is applied first; any fee or
  percentage is then worked out on what is left.
- Percentages are rounded down to a whole cent.
- An amount owed is never negative, and nothing is charged on a settled invoice.
- Entries dated after the day being asked about are ignored.

Tests: `python3 -m unittest discover -s tests -t .`
