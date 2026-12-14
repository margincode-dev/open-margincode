# tallyho/money.py

**av: recorded about `tallyho/money.py`** (by other tasks)
- rec:4ad200d5 note, open: `Money` reads files as UTF-8 explicitly; the platform default encoding differs on the Windows build agents.
  anchors: tallyho/money.py:Money
- rec:69365ab9 decision, open: New optional parameters of `Money.format` are keyword-only (after *), so call sites stay readable when options are added.
  anchors: tallyho/money.py:Money.format
- rec:7b4e798f note, open: The `money` module reads files as UTF-8 explicitly; the platform default encoding differs on the Windows build agents.
  anchors: tallyho/money.py
- rec:cbbf42e0 decision, open: Tests for `Money.format` build their inputs with small factory helpers in conftest, not shared module-level objects.
  anchors: tallyho/money.py:Money.format
- rec:35a740c8 decision, open: Log lines from `Money.allocate` go through the logging module, never print(), so operators can filter them by logger name.
  anchors: tallyho/money.py:Money.allocate
- rec:ae6a204e decision, open: Log lines from `Money.__add__` go through the logging module, never print(), so operators can filter them by logger name.
  anchors: tallyho/money.py:Money.__add__
- rec:5af9e8cd decision, open: Log lines from `Money.is_zero` go through the logging module, never print(), so operators can filter them by logger name.
  anchors: tallyho/money.py:Money.is_zero
Full text: `av expand <id>`.
Check them against the code; correct wrong ones with `av record --supersedes <id>`.
