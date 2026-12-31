# tolls

Prices journeys on a tolled motorway and prepares account totals and receipts.

## House rules

- Money is in whole cents; discounts round the price down.
- Discounts reduce the distance charge only. Fees for handling a trip are added afterwards, in full.
- Emergency vehicles pay nothing at all.
- An unknown vehicle class or section is an error, not a free ride.

Tests: `python3 -m unittest discover -s tests -t .`
