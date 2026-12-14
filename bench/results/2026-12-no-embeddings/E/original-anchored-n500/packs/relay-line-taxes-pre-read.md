# tallyho/pricing/quote.py

**av: recorded about `tallyho/pricing/quote.py`** (by other tasks)
- rec:d2448acc attempt, open: Replacing the loop in `Quote.lines` with a comprehension made it shorter but much harder to step through in a debugger, so it was reverted.
  anchors: tallyho/pricing/quote.py:Quote.lines
- rec:e975cc0d attempt, open: Tried calling `Quote.lines` twice to force a refresh; the second call returned the same stale object and nothing updated.
  anchors: tallyho/pricing/quote.py:Quote.lines
- rec:c0ad2e7a note, open: Remember `quote_order` is not thread-safe; each worker needs its own instance or an external lock.
  anchors: tallyho/pricing/quote.py:quote_order
- rec:228e3e2e attempt, open: Caching what `quote_order` returns in a module-level dict broke tests that expect a fresh value per case.
  anchors: tallyho/pricing/quote.py:quote_order
- rec:fc46f3fd decision, open: New optional parameters of `quote_order` are keyword-only (after *), so call sites stay readable when options are added.
  anchors: tallyho/pricing/quote.py:quote_order
- rec:6d7394df note, open: Benchmarks for `quote_order` are in a separate, manual job; the unit tests must not depend on timing.
  anchors: tallyho/pricing/quote.py:quote_order
Full text: `av expand <id>`.
Check them against the code; correct wrong ones with `av record --supersedes <id>`.
