# payroll

Weekly payslips for hourly staff. All money is in whole pence.

## House rules

- Money is whole pence, and part pence are always dropped.
- Basic pay is the hours up to the 40-hour standard week at the hourly rate. Anything paid on top of
  that is extra pay, not basic pay.
- Pension contributions are worked out on basic pay only.
- Pension comes off before tax.

Tests: `python3 -m unittest discover -s tests -t .`
