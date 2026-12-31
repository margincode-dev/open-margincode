# warranty

Decides appliance warranty claims, totals what they cost and writes the reply to the customer. Money is in whole cents.

## House rules

- We never pay more than the product's price for one claim.
- Shares and percentages are rounded down to a whole cent.
- The excess is the customer's own part of the bill: it comes off last, after any cap or share, on every approved claim.
- A payout is never negative.

Tests: `python3 -m unittest discover -s tests -t .`
