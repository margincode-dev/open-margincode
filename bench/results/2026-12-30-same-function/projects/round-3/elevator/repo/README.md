# lift

Stop planning for a single passenger lift: order of floors, travel time and the car display.

## House rules

- Floor 0 is the ground floor; basements are negative.
- No floor appears twice in a plan.
- A closed floor is never stopped at, whoever asks for it.
- Planning is a pure function of its arguments; the lift keeps no hidden state.

Tests: `python3 -m unittest discover -s tests -t .`
