# payroll

Works out the monthly commission of a sales team.

## House rules

- Commission is earned only on money the company keeps: whatever is taken out of the sales is taken out before any threshold or rate is looked at.
- Money is whole cents, and each percentage is rounded down.
- Commission is never negative.

Tests: `python3 -m unittest discover -s tests -t .`
