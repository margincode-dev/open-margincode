# auction

Bidding on lots in a timed online auction. Money is in whole cents.

## House rules

- A refused bid raises `BidError` and leaves the lot exactly as it was.
- The buy-now price is always enough: a bid that reaches it is never refused for being too small a step.
- Nobody ever pays more than the buy-now price.
- A closed lot takes no bids.

Tests: `python3 -m unittest discover -s tests -t .`
