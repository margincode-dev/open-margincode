# scheduler

A small daily job scheduler and its job list.

## House rules

- Times are naive local times.
- A paused job never runs, and the job list marks it with ` (paused)` at the very end of its line.

Tests: `python3 -m unittest discover -s tests -t .`
