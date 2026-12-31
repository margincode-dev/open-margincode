# newsdesk

Picks the headline a news site shows for each story.

## House rules

- The editor's order of candidates is the order of preference; it settles ties and any fallback.
- A headline that is not allowed to run is never shown, not even as a fallback.
- Showing nothing is expressed as None.

Tests: `python3 -m unittest discover -s tests -t .`
