# lending

Loans, renewals and fines for a town library. Money is in whole pence.

## House rules

- A borrower is never penalised for a day on which the library is closed: such a day does not
  count towards anything measured in days late.
- A fine is never more than the item's replacement price.
- Money is handled as whole pence, never as floats.

Tests: `python3 -m unittest discover -s tests -t .`
