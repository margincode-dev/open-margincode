# tallyho/pricing/quote.py

**av: recorded about `tallyho/pricing/quote.py`** (by other tasks)
- rec:447d24b8 attempt, open: Wrapping `Quote` in a bare try/except with a retry loop hid the real error and made the suite hang on the second pass.
  anchors: tallyho/pricing/quote.py:Quote
- rec:80275bba note, open: Deprecation warnings from `quote_order` are turned into errors in CI (filterwarnings = error), so fix them when they appear.
  anchors: tallyho/pricing/quote.py:quote_order
- rec:7c759091 attempt, open: Taxing each line separately (taxes.tax per line) and rounding per line drifts from Quote.tax by a cent or more. Compute the tax once, then split it across lines by largest remainder.
  anchors: tallyho/pricing/quote.py:quote_order
- rec:033cb172 decision, open: Type hints on `quote_order` use the built-in generics (list[str], dict[str, int]), not the typing aliases.
  anchors: tallyho/pricing/quote.py:quote_order
- rec:895e5981 note, open: The repr of objects around `Quote` shows up in logs, so keep it short and free of large nested data.
  anchors: tallyho/pricing/quote.py:Quote
- rec:b31390bb attempt, open: Caching what `quote_order` returns in a module-level dict broke tests that expect a fresh value per case.
  anchors: tallyho/pricing/quote.py:quote_order
Full text: `av expand <id>`.
Check them against the code; correct wrong ones with `av record --supersedes <id>`.
