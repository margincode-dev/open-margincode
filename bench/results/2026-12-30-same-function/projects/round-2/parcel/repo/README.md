# shipping

Prints address labels for a small online shop.

## House rules

- The label printer does not wrap text itself: any limit on line length holds for every line on the label, whatever it says.
- The weight is always the last thing on a label.
- Postcodes, cities and country codes are printed in capitals.
- A label without a name or a street is refused with `ValueError`.

Tests: `python3 -m unittest discover -s tests -t .`
