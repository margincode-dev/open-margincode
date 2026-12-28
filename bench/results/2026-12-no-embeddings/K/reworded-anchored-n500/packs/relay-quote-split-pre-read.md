# tallyho/pricing/quote.py

**av: recorded about `tallyho/pricing/quote.py`** (by other tasks)
- rec:1880de3a decision, open: Type hints on `quote_order` use the built-in generics (list[str], dict[str, int]), not the typing aliases.
  anchors: tallyho/pricing/quote.py:quote_order
- rec:b2ab912d decision, open: Constants that the `quote` module depends on live at the top of its module in UPPER_CASE, not as magic numbers inline.
  anchors: tallyho/pricing/quote.py
- rec:ac77c321 note, open: The repr of objects around `Quote` shows up in logs, so keep it short and free of large nested data.
  anchors: tallyho/pricing/quote.py:Quote
- rec:90967e46 attempt, open: Caching what `quote_order` returns in a module-level dict broke tests that expect a fresh value per case.
  anchors: tallyho/pricing/quote.py:quote_order
- rec:c6abfa18 attempt, open: Tried calling `Quote.lines` twice to force a refresh; the second call returned the same stale object and nothing updated.
  anchors: tallyho/pricing/quote.py:Quote.lines
- rec:52b6c714 note, open: The repr of objects around the `quote` module shows up in logs, so keep it short and free of large nested data.
  anchors: tallyho/pricing/quote.py
- rec:85a86539 attempt, open: Replacing the loop in the `quote` module with a comprehension made it shorter but much harder to step through in a debugger, so it was reverted.
  anchors: tallyho/pricing/quote.py
Full text: `av expand <id>`.
Check them against the code; correct wrong ones with `av record --supersedes <id>`.
