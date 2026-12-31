# clinic

Appointment slots for a small clinic. Times are minutes after midnight.

## House rules

- Spans include their start and not their end, so back-to-back spans do not overlap.
- Slots stay on the grid counted from opening time; a blocked slot is skipped, not moved.
- Turnaround time belongs to patient appointments. Staff breaks need none.
- No slot runs past closing time.

Tests: `python3 -m unittest discover -s tests -t .`
