# tallyho/pricing/quote.py

**av: recorded about `tallyho/pricing/quote.py`** (by other tasks)
- rec:05407fc9 decision, open: Type hints on `quote_order` use the built-in generics (list[str], dict[str, int]), not the typing aliases.
  anchors: tallyho/pricing/quote.py:quote_order
- rec:65825f72 decision, open: Constants that the `quote` module depends on live at the top of its module in UPPER_CASE, not as magic numbers inline.
  anchors: tallyho/pricing/quote.py
- rec:6f2a4047 note, open: The repr of objects around `Quote` shows up in logs, so keep it short and free of large nested data.
  anchors: tallyho/pricing/quote.py:Quote
- rec:232c53b5 attempt, open: Caching what `quote_order` returns in a module-level dict broke tests that expect a fresh value per case.
  anchors: tallyho/pricing/quote.py:quote_order
- rec:ffad9735 attempt, open: Tried calling `Quote.lines` twice to force a refresh; the second call returned the same stale object and nothing updated.
  anchors: tallyho/pricing/quote.py:Quote.lines
- rec:a0a48440 note, open: The repr of objects around the `quote` module shows up in logs, so keep it short and free of large nested data.
  anchors: tallyho/pricing/quote.py
Full text: `av expand <id>`.
Check them against the code; correct wrong ones with `av record --supersedes <id>`.
