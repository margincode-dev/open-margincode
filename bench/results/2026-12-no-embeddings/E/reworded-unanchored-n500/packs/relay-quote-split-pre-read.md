# tallyho/pricing/quote.py

**av: recorded about `tallyho/pricing/quote.py`** (by other tasks)
- rec:a317142d attempt, open: Wrapping `Quote` in a bare try/except with a retry loop hid the real error and made the suite hang on the second pass.
  anchors: tallyho/pricing/quote.py:Quote
- rec:6d1ba42e decision, open: Type hints on `quote_order` use the built-in generics (list[str], dict[str, int]), not the typing aliases.
  anchors: tallyho/pricing/quote.py:quote_order
- rec:c1597ba5 decision, open: Constants that the `quote` module depends on live at the top of its module in UPPER_CASE, not as magic numbers inline.
  anchors: tallyho/pricing/quote.py
- rec:5e349ba7 note, open: Remember `quote_order` is not thread-safe; each worker needs its own instance or an external lock.
  anchors: tallyho/pricing/quote.py:quote_order
- rec:9f290b3e note, open: The repr of objects around `Quote` shows up in logs, so keep it short and free of large nested data.
  anchors: tallyho/pricing/quote.py:Quote
- rec:1669cc24 attempt, open: Caching what `quote_order` returns in a module-level dict broke tests that expect a fresh value per case.
  anchors: tallyho/pricing/quote.py:quote_order
- rec:52667564 attempt, open: Tried calling `Quote.lines` twice to force a refresh; the second call returned the same stale object and nothing updated.
  anchors: tallyho/pricing/quote.py:Quote.lines
Full text: `av expand <id>`.
Check them against the code; correct wrong ones with `av record --supersedes <id>`.
