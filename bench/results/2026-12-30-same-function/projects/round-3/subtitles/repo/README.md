# subtitles

Breaks subtitle text into lines, checks reading speed and writes SubRip files.

## House rules

- No line is ever longer than the width asked for. This comes before any rule about how lines look.
- Words keep their order, and no letter is lost.
- Typographic niceties (such as not ending a line on a small word) apply only when they can be had
  without breaking the rules above.

Tests: `python3 -m unittest discover -s tests -t .`
