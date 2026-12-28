# tallyho/pricing/quote.py

**av: recorded about `tallyho/pricing/quote.py`** (by other tasks)
- rec:754991e0 note, open: The repr of objects around `Quote` shows up in logs, so keep it short and free of large nested data.
  anchors: tallyho/pricing/quote.py:Quote
- rec:8ce8183f note, open: The repr of objects around the `quote` module shows up in logs, so keep it short and free of large nested data.
  anchors: tallyho/pricing/quote.py
- rec:917e51ae decision, open: Type hints on `quote_order` use the built-in generics (list[str], dict[str, int]), not the typing aliases.
  anchors: tallyho/pricing/quote.py:quote_order
- rec:dfbe248e attempt, open: Replacing the loop in the `quote` module with a comprehension made it shorter but much harder to step through in a debugger, so it was reverted.
  anchors: tallyho/pricing/quote.py
- rec:202dee2c attempt, open: Moving the imports inside `Quote.lines` to speed up start-up saved under a millisecond and confused the linter.
  anchors: tallyho/pricing/quote.py:Quote.lines
- rec:61b28671 attempt, open: Caching what `quote_order` returns in a module-level dict broke tests that expect a fresh value per case.
  anchors: tallyho/pricing/quote.py:quote_order
- rec:4804b533 attempt, open: Tried calling `Quote.lines` twice to force a refresh; the second call returned the same stale object and nothing updated.
  anchors: tallyho/pricing/quote.py:Quote.lines
Full text: `av expand <id>`.
Check them against the code; correct wrong ones with `av record --supersedes <id>`.
