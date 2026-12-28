# tallyho/ledger.py

**av: recorded about `tallyho/ledger.py`** (by other tasks)
- rec:b2a2034b note, open: The repr of objects around `Entry` shows up in logs, so keep it short and free of large nested data.
  anchors: tallyho/ledger.py:Entry
- rec:fdc4a83e note, open: `Ledger` reads files as UTF-8 explicitly; the platform default encoding differs on the Windows build agents.
  anchors: tallyho/ledger.py:Ledger
- rec:cad03e7d attempt, open: Adding type: ignore comments around `Ledger` to quiet the checker hid a real Optional bug two callers up.
  anchors: tallyho/ledger.py:Ledger
- rec:df074d49 decision, open: `Ledger.record_sale` keeps its docstring as the one place its behaviour is described; the README only links to it.
  anchors: tallyho/ledger.py:Ledger.record_sale
- rec:1573cd14 decision, open: The `ledger` module keeps its docstring as the one place its behaviour is described; the README only links to it.
  anchors: tallyho/ledger.py
- rec:a7ce47a8 note, open: `Ledger` is on the hot path of the nightly batch job; profile before adding work to it.
  anchors: tallyho/ledger.py:Ledger
- rec:3205eeab note, open: Deprecation warnings from `Ledger.balances` are turned into errors in CI (filterwarnings = error), so fix them when they appear.
  anchors: tallyho/ledger.py:Ledger.balances
Full text: `av expand <id>`.
Check them against the code; correct wrong ones with `av record --supersedes <id>`.
