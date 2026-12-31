# pharmacy

Works out when patients on repeat prescriptions can collect their next refill, and writes reminders.

## House rules

- A patient must never run out: when a collection day has to move, move it earlier.
- A collection date is never in the past.
- Whatever reason a date was chosen for, the date handed to a patient is one the counter is open.
  First decide which day the patient needs, then fit it to the opening days.
- A prescription with no refills left gets no date at all.

Tests: `python3 -m unittest discover -s tests -t .`
