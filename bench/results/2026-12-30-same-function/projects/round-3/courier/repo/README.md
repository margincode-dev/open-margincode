# courier

Plans the delivery rounds of a bicycle courier depot and prints the rider's sheet.

## House rules

- A round is never heavier than the bike's capacity. If a delivery cannot be made within it, raise
  `ValueError` and name the parcels; never drop one silently.
- Express parcels are delivered before everything else. Urgency belongs to the doorstep: a rider who
  calls at an address early hands over everything going there.
- Where nothing else decides, walk streets alphabetically, then by house number (case ignored).

Tests: `python3 -m unittest discover -s tests -t .`
