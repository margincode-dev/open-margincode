# warehouse

Decides what to reorder from recent daily sales.

## House rules

- An order is never negative.
- Limits of the supplier and of the building are both hard: an order must satisfy every one of
  them at once. When the full need cannot be met within them, order the largest quantity that
  satisfies them all, even if that leaves a shortfall (possibly nothing).

Tests: `python3 -m unittest discover -s tests -t .`
