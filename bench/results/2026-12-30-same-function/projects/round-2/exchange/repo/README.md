# exchange

Converts money at the desk's published rates.

## House rules

- All amounts and rates are `Decimal`.
- Round only the final result, always down, to the target currency's smallest unit.
- A fee is charged once per exchange the customer asks for, however many rates are used to work it
  out, and never when no money changes currency.
- A missing rate raises `UnknownRate`; rates are never invented.

Tests: `python3 -m unittest discover -s tests -t .`
