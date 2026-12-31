# logs

Formats structured log events as one text line each.

## House rules

- One event is exactly one line.
- Secrets never reach the output. Anything that hides a secret happens before the line is
  measured, shortened or otherwise cut.
- A length limit counts every character of the finished line, including any marker added.

Tests: `python3 -m unittest discover -s tests -t .`
