# layers

Merges layered JSON configuration.

## House rules

- Merging never changes its inputs.
- A locked or protected setting keeps its value from the base layer whatever a later layer tries to
  do with it.
- Settings are named by dotted paths from the top level, for example `server.port`.
- A layer that says nothing about a setting leaves it alone.

Tests: `python3 -m unittest discover -s tests -t .`
