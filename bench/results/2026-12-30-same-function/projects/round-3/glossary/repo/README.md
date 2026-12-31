# glossary

Links the terms of a project glossary wherever a Markdown page mentions them.

## House rules

- Terms match whole words only, whatever their case, and the page keeps its own spelling.
- Code is not prose: whatever is in a code span is never edited and does not count as a mention to link.
- Where two terms overlap, the longer one wins.
- Standard library only; no Markdown parser.

Tests: `python3 -m unittest discover -s tests -t .`
