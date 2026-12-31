# netcall

A small helper for retrying flaky network calls.

## House rules

- Only transient errors are retried.
- A wait the server asks for is never shortened: limits of our own apply only to waits we choose.
- No waiting after the last attempt.
- Time is only spent through the `sleep` argument, so tests run instantly.

Tests: `python3 -m unittest discover -s tests -t .`
