# tallyho/ledger.py

**av: recorded about `tallyho/ledger.py`** (by other tasks)
- rec:0c69afbc decision, open: `Ledger.record_sale` keeps its docstring as the one place its behaviour is described; the README only links to it.
  anchors: tallyho/ledger.py:Ledger.record_sale
- rec:5a46b053 attempt, open: Adding type: ignore comments around `Ledger` to quiet the checker hid a real Optional bug two callers up.
  anchors: tallyho/ledger.py:Ledger
- rec:c6586bf6 decision, open: New optional parameters of `Ledger.record_sale` are keyword-only (after *), so call sites stay readable when options are added.
  anchors: tallyho/ledger.py:Ledger.record_sale
- rec:c08747fd note, open: Benchmarks for `Ledger.record_sale` are in a separate, manual job; the unit tests must not depend on timing.
  anchors: tallyho/ledger.py:Ledger.record_sale
- rec:b50a73db attempt, open: Tried calling `Ledger.record_sale` twice to force a refresh; the second call returned the same stale object and nothing updated.
  anchors: tallyho/ledger.py:Ledger.record_sale
- rec:4145b93e note, open: Deprecation warnings from `Ledger.record_sale` are turned into errors in CI (filterwarnings = error), so fix them when they appear.
  anchors: tallyho/ledger.py:Ledger.record_sale
Full text: `av expand <id>`.
Check them against the code; correct wrong ones with `av record --supersedes <id>`.
