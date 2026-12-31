# club

Keeps the ratings of a chess club up to date.

## House rules

- Each player's change is worked out from the ratings both had before the game.
- Changes are rounded to whole points, each player's separately.
- Any limit on a rating is applied last, to the final number.

Tests: `python3 -m unittest discover -s tests -t .`
