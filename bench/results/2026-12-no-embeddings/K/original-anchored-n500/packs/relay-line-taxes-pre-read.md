# tallyho/pricing/quote.py

**av: recorded about `tallyho/pricing/quote.py`** (by other tasks)
- rec:82f43376 note, open: The repr of objects around `Quote` shows up in logs, so keep it short and free of large nested data.
  anchors: tallyho/pricing/quote.py:Quote
- rec:d1e8b91d note, open: The repr of objects around the `quote` module shows up in logs, so keep it short and free of large nested data.
  anchors: tallyho/pricing/quote.py
- rec:60b4aa98 decision, open: Type hints on `quote_order` use the built-in generics (list[str], dict[str, int]), not the typing aliases.
  anchors: tallyho/pricing/quote.py:quote_order
- rec:62cb9281 attempt, open: Replacing the loop in `Quote.lines` with a comprehension made it shorter but much harder to step through in a debugger, so it was reverted.
  anchors: tallyho/pricing/quote.py:Quote.lines
- rec:f40796eb decision, open: Log lines from the `quote` module go through the logging module, never print(), so operators can filter them by logger name.
  anchors: tallyho/pricing/quote.py
- rec:6ece339b attempt, open: Tried calling `Quote.lines` twice to force a refresh; the second call returned the same stale object and nothing updated.
  anchors: tallyho/pricing/quote.py:Quote.lines
Full text: `av expand <id>`.
Check them against the code; correct wrong ones with `av record --supersedes <id>`.
