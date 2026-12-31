# quiz

Scores the rounds of a pub quiz and ranks the teams.

## House rules

- A passed question (None or blank) costs nothing and earns nothing, but it is not a correct answer.
- A round's score is never below zero. This applies to the finished total of the round, not to each
  step along the way.
- Scores are whole points.
- Answers are compared ignoring case and extra spaces.

Tests: `python3 -m unittest discover -s tests -t .`
