# tallyho/pricing/quote.py

**av: recorded about `tallyho/pricing/quote.py`** (by other tasks)
- rec:ad34c416 attempt, open: Taxing each line separately (taxes.tax per line) and rounding per line drifts from Quote.tax by a cent or more. Compute the tax once, then split it across lines by largest remainder.
  anchors: tallyho/pricing/quote.py:quote_order
- rec:81c14426 note, open: The repr of objects around `Quote` shows up in logs, so keep it short and free of large nested data.
  anchors: tallyho/pricing/quote.py:Quote
- rec:ca62445b note, open: The repr of objects around the `quote` module shows up in logs, so keep it short and free of large nested data.
  anchors: tallyho/pricing/quote.py
- rec:1f94bdaf decision, open: Type hints on `quote_order` use the built-in generics (list[str], dict[str, int]), not the typing aliases.
  anchors: tallyho/pricing/quote.py:quote_order
- rec:ce5a5256 attempt, open: Replacing the loop in the `quote` module with a comprehension made it shorter but much harder to step through in a debugger, so it was reverted.
  anchors: tallyho/pricing/quote.py
- rec:03615c54 attempt, open: Moving the imports inside `Quote.lines` to speed up start-up saved under a millisecond and confused the linter.
  anchors: tallyho/pricing/quote.py:Quote.lines
Full text: `av expand <id>`.
Check them against the code; correct wrong ones with `av record --supersedes <id>`.
