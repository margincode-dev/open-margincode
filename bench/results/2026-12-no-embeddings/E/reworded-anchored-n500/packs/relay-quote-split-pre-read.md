# tallyho/pricing/quote.py

**av: recorded about `tallyho/pricing/quote.py`** (by other tasks)
- rec:72be4be2 attempt, open: Taxing each line separately (taxes.tax per line) and rounding per line drifts from Quote.tax by a cent or more. Compute the tax once, then split it across lines by largest remainder.
  anchors: tallyho/pricing/quote.py:quote_order
- rec:9eb285e3 decision, open: Type hints on `quote_order` use the built-in generics (list[str], dict[str, int]), not the typing aliases.
  anchors: tallyho/pricing/quote.py:quote_order
- rec:6e97d4fc attempt, open: Wrapping `Quote` in a bare try/except with a retry loop hid the real error and made the suite hang on the second pass.
  anchors: tallyho/pricing/quote.py:Quote
- rec:db932c3d decision, open: Constants that the `quote` module depends on live at the top of its module in UPPER_CASE, not as magic numbers inline.
  anchors: tallyho/pricing/quote.py
- rec:a64890e1 note, open: Remember `quote_order` is not thread-safe; each worker needs its own instance or an external lock.
  anchors: tallyho/pricing/quote.py:quote_order
- rec:dc556bae note, open: The repr of objects around `Quote` shows up in logs, so keep it short and free of large nested data.
  anchors: tallyho/pricing/quote.py:Quote
Full text: `av expand <id>`.
Check them against the code; correct wrong ones with `av record --supersedes <id>`.
