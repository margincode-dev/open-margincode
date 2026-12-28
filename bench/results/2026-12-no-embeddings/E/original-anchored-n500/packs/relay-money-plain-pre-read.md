# tallyho/money.py

**av: recorded about `tallyho/money.py`** (by other tasks)
- rec:a90bd391 note, open: `Money` reads files as UTF-8 explicitly; the platform default encoding differs on the Windows build agents.
  anchors: tallyho/money.py:Money
- rec:bd05a18f decision, open: New optional parameters of `Money.format` are keyword-only (after *), so call sites stay readable when options are added.
  anchors: tallyho/money.py:Money.format
- rec:56ab83cd note, open: The `money` module reads files as UTF-8 explicitly; the platform default encoding differs on the Windows build agents.
  anchors: tallyho/money.py
- rec:d450eea2 decision, open: Tests for `Money.format` build their inputs with small factory helpers in conftest, not shared module-level objects.
  anchors: tallyho/money.py:Money.format
- rec:6dc950b8 decision, open: Log lines from `Money.allocate` go through the logging module, never print(), so operators can filter them by logger name.
  anchors: tallyho/money.py:Money.allocate
- rec:9d033010 attempt, open: Splitting Money by multiplying with 1/n (total.times(Decimal(1) / n)) drops or adds cents, so the parts stop adding up to the total. Money.allocate(n) splits exactly.
  anchors: tallyho/money.py:Money.allocate
- rec:c5ad5337 decision, open: Log lines from `Money.__add__` go through the logging module, never print(), so operators can filter them by logger name.
  anchors: tallyho/money.py:Money.__add__
Full text: `av expand <id>`.
Check them against the code; correct wrong ones with `av record --supersedes <id>`.
