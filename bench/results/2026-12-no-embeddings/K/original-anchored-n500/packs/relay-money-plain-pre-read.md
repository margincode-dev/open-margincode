# tallyho/money.py

**av: recorded about `tallyho/money.py`** (by other tasks)
- rec:d71c0691 attempt, open: Currencies have different minor units (JPY 0 decimals, KWD 3). A fixed :.2f or minor/100 prints 1200 yen as 12.00 and drops a KWD digit. Take the decimals from _exponent(currency).
  anchors: tallyho/money.py:Money.format
- rec:e4f5118a note, open: `Money` reads files as UTF-8 explicitly; the platform default encoding differs on the Windows build agents.
  anchors: tallyho/money.py:Money
- rec:dd614aa9 note, open: The `money` module reads files as UTF-8 explicitly; the platform default encoding differs on the Windows build agents.
  anchors: tallyho/money.py
- rec:877e4897 attempt, open: Moving the imports inside `Money.amount` to speed up start-up saved under a millisecond and confused the linter.
  anchors: tallyho/money.py:Money.amount
- rec:e4f7cd55 decision, open: Tests for `Money.format` build their inputs with small factory helpers in conftest, not shared module-level objects.
  anchors: tallyho/money.py:Money.format
- rec:265267fc decision, open: New optional parameters of `Money.format` are keyword-only (after *), so call sites stay readable when options are added.
  anchors: tallyho/money.py:Money.format
Full text: `av expand <id>`.
Check them against the code; correct wrong ones with `av record --supersedes <id>`.
