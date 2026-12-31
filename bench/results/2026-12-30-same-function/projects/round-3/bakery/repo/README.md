# bakery

Plans the single deck oven of a neighbourhood bakery: slots, lateness and the rota.

## House rules

- Times are whole minutes after midnight.
- Batches are baked in the order the baker lists them; the plan never reorders them.
- The oven can heat or cool while it stands empty, so time spent waiting for dough counts towards a temperature change.
- The first batch of the day finds the oven already at its temperature.

Tests: `python3 -m unittest discover -s tests -t .`
