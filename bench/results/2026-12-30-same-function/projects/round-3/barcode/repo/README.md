# barcode

Checks and prints the product codes used by a shop's stock system.

## House rules

- Codes are handled as strings; leading zeros matter.
- `is_valid` answers True or False and never raises for a string.
- Every code format the shop accepts is treated alike: whatever is forgiven or required in how one is written applies to all of them.
- A check digit is always verified; length alone is never enough.

Tests: `python3 -m unittest discover -s tests -t .`
