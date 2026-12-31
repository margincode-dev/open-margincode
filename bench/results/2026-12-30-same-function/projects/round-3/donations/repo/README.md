# charity

Keeps count of gifts to a charity's campaigns: totals, donors and the poster line.

## House rules

- Money is in whole pence; fractions of a penny are rounded down, gift by gift.
- A refunded gift counts for nothing, anywhere.
- A sponsor matches only money that donors themselves gave, never tax reclaimed on it.
- `parse_gift` is the only place that reads text amounts.

Tests: `python3 -m unittest discover -s tests -t .`
