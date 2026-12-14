# tallyho/ledger.py

**av: recorded about `tallyho/ledger.py`** (by other tasks)
- rec:48a1730d decision, open: `Ledger.record_sale` keeps its docstring as the one place its behaviour is described; the README only links to it.
  anchors: tallyho/ledger.py:Ledger.record_sale
- rec:f2675c7c attempt, open: Adding type: ignore comments around `Ledger` to quiet the checker hid a real Optional bug two callers up.
  anchors: tallyho/ledger.py:Ledger
- rec:40bf5768 decision, open: New optional parameters of `Ledger.record_sale` are keyword-only (after *), so call sites stay readable when options are added.
  anchors: tallyho/ledger.py:Ledger.record_sale
- rec:3e3a680e note, open: Benchmarks for `Ledger.record_sale` are in a separate, manual job; the unit tests must not depend on timing.
  anchors: tallyho/ledger.py:Ledger.record_sale
- rec:b92d3f37 note, open: Deprecation warnings from `Ledger.record_sale` are turned into errors in CI (filterwarnings = error), so fix them when they appear.
  anchors: tallyho/ledger.py:Ledger.record_sale
- rec:7197d638 attempt, open: Tried calling `Ledger.record_sale` twice to force a refresh; the second call returned the same stale object and nothing updated.
  anchors: tallyho/ledger.py:Ledger.record_sale
Full text: `av expand <id>`.
Check them against the code; correct wrong ones with `av record --supersedes <id>`.
