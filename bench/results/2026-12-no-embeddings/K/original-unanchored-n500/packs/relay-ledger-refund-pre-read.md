# tallyho/ledger.py

**av: recorded about `tallyho/ledger.py`** (by other tasks)
- rec:6a2f9d4e attempt, open: Tried calling `Ledger.post` twice to force a refresh; the second call returned the same stale object and nothing updated.
  anchors: tallyho/ledger.py:Ledger.post
- rec:e4c837bc decision, open: `Ledger.record_sale` keeps its docstring as the one place its behaviour is described; the README only links to it.
  anchors: tallyho/ledger.py:Ledger.record_sale
- rec:dab246ad note, open: Benchmarks for `Ledger.record_sale` are in a separate, manual job; the unit tests must not depend on timing.
  anchors: tallyho/ledger.py:Ledger.record_sale
- rec:8f99f5b5 note, open: Deprecation warnings from `Ledger.record_sale` are turned into errors in CI (filterwarnings = error), so fix them when they appear.
  anchors: tallyho/ledger.py:Ledger.record_sale
- rec:db5ae83e decision, open: New optional parameters of `Ledger.record_sale` are keyword-only (after *), so call sites stay readable when options are added.
  anchors: tallyho/ledger.py:Ledger.record_sale
- rec:767c80cb decision, open: Type hints on `Ledger.record_sale` use the built-in generics (list[str], dict[str, int]), not the typing aliases.
  anchors: tallyho/ledger.py:Ledger.record_sale
Full text: `av expand <id>`.
Check them against the code; correct wrong ones with `av record --supersedes <id>`.
