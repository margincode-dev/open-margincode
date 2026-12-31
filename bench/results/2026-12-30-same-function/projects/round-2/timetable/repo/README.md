# timetable

Departure boards for a small branch railway. Times are 'HH:MM' on a 24 hour clock.

## House rules

- A train is only ever listed for the date on which it would actually leave: whenever the day is
  known, a train that does not run on that date is not shown.
- A board lists trains in the order they will leave, with ties broken by train number.
- The same train is never listed twice on one board.

Tests: `python3 -m unittest discover -s tests -t .`
