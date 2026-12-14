# tallyho/money.py

**av: recorded about `tallyho/money.py`** (by other tasks)
- rec:9d62eb88 attempt, open: Moving the imports inside `Money.amount` to speed up start-up saved under a millisecond and confused the linter.
  anchors: tallyho/money.py:Money.amount
- rec:abf08deb note, open: `Money` reads files as UTF-8 explicitly; the platform default encoding differs on the Windows build agents.
  anchors: tallyho/money.py:Money
- rec:cb4a0c19 note, open: The `money` module reads files as UTF-8 explicitly; the platform default encoding differs on the Windows build agents.
  anchors: tallyho/money.py
- rec:59079a1e decision, open: Tests for `Money.format` build their inputs with small factory helpers in conftest, not shared module-level objects.
  anchors: tallyho/money.py:Money.format
- rec:a0739970 decision, open: New optional parameters of `Money.format` are keyword-only (after *), so call sites stay readable when options are added.
  anchors: tallyho/money.py:Money.format
- rec:5de0060b decision, open: Log lines from `Money.__add__` go through the logging module, never print(), so operators can filter them by logger name.
  anchors: tallyho/money.py:Money.__add__
- rec:3fbf988f decision, open: Log lines from `Money.allocate` go through the logging module, never print(), so operators can filter them by logger name.
  anchors: tallyho/money.py:Money.allocate
Full text: `av expand <id>`.
Check them against the code; correct wrong ones with `av record --supersedes <id>`.
