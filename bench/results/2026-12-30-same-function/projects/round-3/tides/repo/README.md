# harbour

Tide predictions for a small harbour: readings, safe passage windows and the office notice.

## House rules

- Heights are whole centimetres above chart datum; times are local and naive.
- A window starts and ends on a sample; nothing is interpolated.
- Any limit on how long a window must be applies to the time a boat can really use, after every other cut to the window.
- Functions do not change the lists they are given.

Tests: `python3 -m unittest discover -s tests -t .`
