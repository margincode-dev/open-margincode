# mixtape

Builds playlists from a personal music library.

## House rules

- What the listener asks for by name is always included, even where an automatic rule would leave it out.
- Everything on a playlist, however it got there, counts toward the playlist's limits.
- A track appears at most once.
- The library passed in is never modified.

Tests: `python3 -m unittest discover -s tests -t .`
