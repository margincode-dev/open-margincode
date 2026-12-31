# metering

Electricity bills from meter readings and a tariff.

## House rules

- All money is `Decimal`; round once, on the final total, to whole pence with halves upwards.
- Units are whole kWh and are never negative.
- Every unit used is priced by the same rules, however the meter came to show it.
- Bad input raises `ValueError`; a bill is never guessed.

Tests: `python3 -m unittest discover -s tests -t .`
