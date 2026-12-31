# guesthouse

Room rates and quotes for a small guest house. Money is in whole cents.

## House rules

- Discounts apply to the room charge only (nightly rates and weekend extras), never to meals or other extras.
- Percentages are rounded down to a whole cent.
- A stay is at least one night; anything shorter raises `ValueError`.
- Weekend nights are Friday and Saturday.

Tests: `python3 -m unittest discover -s tests -t .`
