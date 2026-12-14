# tallyho/ledger.py

**av: recorded about `tallyho/ledger.py`** (by other tasks)
- rec:7b0d9485 attempt, open: Tried calling `Ledger.record_sale` twice to force a refresh; the second call returned the same stale object and nothing updated.
  anchors: tallyho/ledger.py:Ledger.record_sale
- rec:9da59f71 decision, open: `Ledger.record_sale` keeps its docstring as the one place its behaviour is described; the README only links to it.
  anchors: tallyho/ledger.py:Ledger.record_sale
- rec:7ddb2548 decision, open: New optional parameters of `Ledger.record_sale` are keyword-only (after *), so call sites stay readable when options are added.
  anchors: tallyho/ledger.py:Ledger.record_sale
- rec:e4f2f28b note, open: Benchmarks for `Ledger.record_sale` are in a separate, manual job; the unit tests must not depend on timing.
  anchors: tallyho/ledger.py:Ledger.record_sale
- rec:4ba0c75d attempt, open: Tried calling `Ledger.post` twice to force a refresh; the second call returned the same stale object and nothing updated.
  anchors: tallyho/ledger.py:Ledger.post
- rec:cef1cb62 decision, open: Constants that `Ledger.record_sale` depends on live at the top of its module in UPPER_CASE, not as magic numbers inline.
  anchors: tallyho/ledger.py:Ledger.record_sale
Full text: `av expand <id>`.
Check them against the code; correct wrong ones with `av record --supersedes <id>`.
