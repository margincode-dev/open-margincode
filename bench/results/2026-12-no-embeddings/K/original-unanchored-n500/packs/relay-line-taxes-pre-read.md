# tallyho/pricing/quote.py

**av: recorded about `tallyho/pricing/quote.py`** (by other tasks)
- rec:bf9eee16 decision, open: Type hints on `quote_order` use the built-in generics (list[str], dict[str, int]), not the typing aliases.
  anchors: tallyho/pricing/quote.py:quote_order
- rec:f8b77dcf attempt, open: Replacing the loop in `Quote.lines` with a comprehension made it shorter but much harder to step through in a debugger, so it was reverted.
  anchors: tallyho/pricing/quote.py:Quote.lines
- rec:ed27d6c9 decision, open: Log lines from the `quote` module go through the logging module, never print(), so operators can filter them by logger name.
  anchors: tallyho/pricing/quote.py
- rec:c0ed7aac attempt, open: Tried calling `Quote.lines` twice to force a refresh; the second call returned the same stale object and nothing updated.
  anchors: tallyho/pricing/quote.py:Quote.lines
- rec:8d55e6bc attempt, open: Moving the imports inside `Quote.lines` to speed up start-up saved under a millisecond and confused the linter.
  anchors: tallyho/pricing/quote.py:Quote.lines
- rec:b0ac97f7 note, open: Remember `quote_order` is not thread-safe; each worker needs its own instance or an external lock.
  anchors: tallyho/pricing/quote.py:quote_order
Full text: `av expand <id>`.
Check them against the code; correct wrong ones with `av record --supersedes <id>`.
