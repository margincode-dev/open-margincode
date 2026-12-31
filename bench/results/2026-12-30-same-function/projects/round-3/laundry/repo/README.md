# washing

Sorts a household's washing into machine loads by colour and temperature.

## House rules

- Colours and temperatures are never mixed in a load.
- Whatever limit applies to a load applies however the load is filled.
- An item heavier than the limit still gets a load to itself; nothing is left unwashed.
- Loads are listed by colour, then temperature.

Tests: `python3 -m unittest discover -s tests -t .`
