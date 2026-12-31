# garden

Works out when each drip irrigation valve of a market garden is open.

## House rules

- A zone gets all the water it needs or none at all; never a part of it.
- Only one valve is open at a time, and zones are taken in the order given.
- Run times are whole minutes, rounded up.
- A zone that needs no water does not appear in the plan.

Tests: `python3 -m unittest discover -s tests -t .`
