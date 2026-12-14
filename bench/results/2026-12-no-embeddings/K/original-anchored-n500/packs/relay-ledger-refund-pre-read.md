# tallyho/ledger.py

**av: recorded about `tallyho/ledger.py`** (by other tasks)
- rec:1e32e307 attempt, open: Tried calling `Ledger.post` twice to force a refresh; the second call returned the same stale object and nothing updated.
  anchors: tallyho/ledger.py:Ledger.post
- rec:8cca740a decision, open: `Ledger.record_sale` keeps its docstring as the one place its behaviour is described; the README only links to it.
  anchors: tallyho/ledger.py:Ledger.record_sale
- rec:5757b3ba note, open: Benchmarks for `Ledger.record_sale` are in a separate, manual job; the unit tests must not depend on timing.
  anchors: tallyho/ledger.py:Ledger.record_sale
- rec:3521c0e3 note, open: Deprecation warnings from `Ledger.record_sale` are turned into errors in CI (filterwarnings = error), so fix them when they appear.
  anchors: tallyho/ledger.py:Ledger.record_sale
- rec:2551c8a3 decision, open: New optional parameters of `Ledger.record_sale` are keyword-only (after *), so call sites stay readable when options are added.
  anchors: tallyho/ledger.py:Ledger.record_sale
- rec:dbe6cb2d decision, open: Type hints on `Ledger.record_sale` use the built-in generics (list[str], dict[str, int]), not the typing aliases.
  anchors: tallyho/ledger.py:Ledger.record_sale
Full text: `av expand <id>`.
Check them against the code; correct wrong ones with `av record --supersedes <id>`.
