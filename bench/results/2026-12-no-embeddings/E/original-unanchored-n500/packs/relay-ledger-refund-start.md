## Task
# relay-ledger-refund · relay-ledger-refund · open
Goal: Accounting needs refunds booked. Add `Ledger.record_refund(on, order_id, quote)`, which books the refund of a paid order whose sale was booked with record_sale.
Workspace: /home/op/bench-work/nb-e/ws/bfp59a9-relay-ledger-refund-av-1/relay-ledger-refund
Changed (0): nothing yet

## Map
- tallyho/ledger.py
- tallyho/pricing/quote.py
- tallyho/models.py
- tallyho/money.py
- tallyho/pricing/tax.py
- tallyho/workflow.py
- tallyho/config.py
- tallyho/errors.py
- tallyho/pricing/coupons.py
- tallyho/report/csv_export.py

## Decisions & dead ends
Claims by earlier agents: check against the code; correct wrong ones with `av record --supersedes rec:…`
- rec:bfdb9b63 attempt, open: Tried calling `Ledger.record_sale` twice to force a refresh; the second call returned the same stale object and nothing updated.
  anchors: tallyho/ledger.py:Ledger.record_sale
- rec:458e5017 attempt, open: Caching what `Ledger.record_sale` returns in a module-level dict broke tests that expect a fresh value per case.
  anchors: tallyho/ledger.py:Ledger.record_sale
- rec:9452391e decision, open: `Quote` keeps its docstring as the one place its behaviour is describe…

## Code
- sym:5333 Ledger.record_sale (tallyho/ledger.py:37-44)
- sym:5331 Ledger (tallyho/ledger.py:24-53)
  class Ledger:
- sym:5452 Workflow.pay (tallyho/workflow.py:41-44)
- sym:5385 quote_order (tallyho/pricing/quote.py:30-53)
- sym:5383 Quote (tallyho/pricing/quote.py:16-27)
- sym:5330 Entry (tallyho/ledger.py:15-20)
- sym:5395 product_to_record (tallyho/repository.py:14-16)
- sym:5336 OrderStatus (tallyho/models.py:14-19)
- sym:5344 Order (tallyho/models.py:64-109)
- sym:5448 Workflow (tallyho/workflow.py:23-50)

---
tokens: 718/800
omitted 201 lower-ranked items (expand an id for detail):
- tallyho/pricing/discounts.py
- tallyho/repository.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- rec:8f6c28ef attempt, open: Moving the imports inside `Ledger.record_sale` to speed up start-up sa…
- rec:7e097ba5 attempt, open: Wrapping `Quote` in a bare try/except with a retry loop hid the real e…
- rec:770a4cbe decision, open: New optional parameters of `Ledger.record_sale` are keyword-only (afte…
- rec:b7bd9f51 decision, open: Type hints on `Ledger.record_sale` use the built-in generics (list[str…
- … and 194 more
