# loyalty

Loyalty points for a neighbourhood shop: earning, rewards and the till slip. Money is in whole cents.

## House rules

- Only money actually paid for qualifying goods earns anything: excluded categories and vouchers are taken out first.
- Tier rates apply to points earned by spending. Flat bonuses are the same for everyone.
- Points are whole numbers, rounded down once, at the end of the calculation.

Tests: `python3 -m unittest discover -s tests -t .`
