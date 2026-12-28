# tallyho/money.py

**av: recorded about `tallyho/money.py`** (by other tasks)
- rec:594cd48a attempt, open: Caching what `Money.__str__` returns in a module-level dict broke tests that expect a fresh value per case.
  anchors: tallyho/money.py:Money.__str__
- rec:6378daf1 note, open: `Money` reads files as UTF-8 explicitly; the platform default encoding differs on the Windows build agents.
  anchors: tallyho/money.py:Money
- rec:8da7619d note, open: The `money` module reads files as UTF-8 explicitly; the platform default encoding differs on the Windows build agents.
  anchors: tallyho/money.py
- rec:b0258298 decision, open: New optional parameters of `Money.format` are keyword-only (after *), so call sites stay readable when options are added.
  anchors: tallyho/money.py:Money.format
- rec:427e2732 decision, open: New optional parameters of `Money` are keyword-only (after *), so call sites stay readable when options are added.
  anchors: tallyho/money.py:Money
- rec:f42aa61b attempt, open: Caching what `Money.__sub__` returns in a module-level dict broke tests that expect a fresh value per case.
  anchors: tallyho/money.py:Money.__sub__
- rec:ecca0fcd decision, open: New optional parameters of `Money.is_zero` are keyword-only (after *), so call sites stay readable when options are added.
  anchors: tallyho/money.py:Money.is_zero
Full text: `av expand <id>`.
Check them against the code; correct wrong ones with `av record --supersedes <id>`.
