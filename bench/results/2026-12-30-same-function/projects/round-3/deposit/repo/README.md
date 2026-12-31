# savings

Keeps savings accounts for a small credit union and works out the interest they earn.

## House rules

- Money is whole cents and arithmetic is in `Decimal`. Round once, half to even, on the final total.
- Interest is worked out day by day on the closing balance, on a 365-day year.
- An account's base rate is what it earns on every cent. Any bonus is a margin added on top of the
  base rate in force that day, never a replacement for it.
- An empty account earns nothing.

Tests: `python3 -m unittest discover -s tests -t .`
