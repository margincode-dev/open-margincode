# rota

Builds the shift rota for a food bank's volunteers and the notice that goes on the wall.

## House rules

- Nobody is put on a shift they cannot cover (wrong weekday or missing skill).
- Every limit on who may take a shift holds at once; no limit is relaxed to fill a gap.
- A shift nobody may take stays empty (None) and shows as needed.
- The same input always gives the same rota; ties go to the earlier name.

Tests: `python3 -m unittest discover -s tests -t .`
