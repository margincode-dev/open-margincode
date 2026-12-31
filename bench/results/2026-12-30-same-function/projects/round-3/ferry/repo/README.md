# deck

Plans which booked vehicles board a small ferry.

## House rules

- Every limit of the deck applies to every vehicle, without exception.
- Between vehicles of equal standing, booking order is respected.
- A vehicle that cannot board does not block the ones behind it.
- Both returned lists keep the order in which the vehicles were considered.

Tests: `python3 -m unittest discover -s tests -t .`
