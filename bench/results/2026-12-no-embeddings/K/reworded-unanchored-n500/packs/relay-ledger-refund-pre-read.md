# tallyho/ledger.py

**av: recorded about `tallyho/ledger.py`** (by other tasks)
- rec:7725b58d note, open: `Ledger` reads files as UTF-8 explicitly; the platform default encoding differs on the Windows build agents.
  anchors: tallyho/ledger.py:Ledger
- rec:faa29e2c attempt, open: Adding type: ignore comments around `Ledger` to quiet the checker hid a real Optional bug two callers up.
  anchors: tallyho/ledger.py:Ledger
- rec:7ae7e1e1 decision, open: `Ledger.record_sale` keeps its docstring as the one place its behaviour is described; the README only links to it.
  anchors: tallyho/ledger.py:Ledger.record_sale
- rec:03105393 decision, open: The `ledger` module keeps its docstring as the one place its behaviour is described; the README only links to it.
  anchors: tallyho/ledger.py
- rec:f7ea5025 note, open: `Ledger` is on the hot path of the nightly batch job; profile before adding work to it.
  anchors: tallyho/ledger.py:Ledger
- rec:414d9e53 note, open: Deprecation warnings from `Ledger.balances` are turned into errors in CI (filterwarnings = error), so fix them when they appear.
  anchors: tallyho/ledger.py:Ledger.balances
- rec:78ef2d5e note, open: Benchmarks for `Ledger.record_sale` are in a separate, manual job; the unit tests must not depend on timing.
  anchors: tallyho/ledger.py:Ledger.record_sale
Full text: `av expand <id>`.
Check them against the code; correct wrong ones with `av record --supersedes <id>`.
