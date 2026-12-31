# harvest

Records grape deliveries at a small winery and works out what each grower is paid.

## House rules

- Weight that is not paid for (crates, spoiled fruit) comes off first; any premium or percentage is then worked out on the money for what is left.
- Money is whole cents, and percentages are rounded down.
- Weights are whole grams and never negative.

Tests: `python3 -m unittest discover -s tests -t .`
