## Task
# relay-ledger-refund · relay-ledger-refund · open
Goal: Accounting needs refunds booked. Add `Ledger.record_refund(on, order_id, quote)`, which books the refund of a paid order whose sale was booked with record_sale.
Workspace: /home/op/bench-work/nb-k/ws/bfp3817-relay-ledger-refund-av-1/relay-ledger-refund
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
- tallyho/pricing/discounts.py

## Decisions & dead ends
Claims by earlier agents: check against the code; correct wrong ones with `av record --supersedes rec:…`
- rec:e2cc5a56 attempt, open: Tried calling `Ledger.record_sale` twice to force a refresh; the second call returned the same stale object and nothing updated.
  anchors: tallyho/ledger.py:Ledger.record_sale
- rec:6e50b0c1 attempt, open: Caching what `Ledger.record_sale` returns in a module-level dict broke tests that expect a fresh value per case.
  anchors: tallyho/ledger.py:Ledger.record_sale

## Code
- sym:5333 Ledger.record_sale (tallyho/ledger.py:37-44)
- sym:5452 Workflow.pay (tallyho/workflow.py:41-44)
  def pay(self, order: Order, on: date) -> None:
- sym:5385 quote_order (tallyho/pricing/quote.py:30-53)
- sym:5383 Quote (tallyho/pricing/quote.py:16-27)
  class Quote:
- sym:5336 OrderStatus (tallyho/models.py:14-19)
- sym:5448 Workflow (tallyho/workflow.py:23-50)
  class Workflow:
- sym:5331 Ledger (tallyho/ledger.py:24-53)
- sym:5447 _ALLOWED (tallyho/workflow.py:14-20)
- sym:5332 Ledger.post (tallyho/ledger.py:28-35)
- sym:5345 Order.currency (tallyho/models.py:73-74)

---
tokens: 714/800
omitted 199 lower-ranked items (expand an id for detail):
- tallyho/report/csv_export.py
- tallyho/repository.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- rec:678a5fbd attempt, open: Moving the imports inside `Ledger.record_sale` to speed up start-up sa…
- rec:b6e9f0dd attempt, open: Wrapping `Quote` in a bare try/except with a retry loop hid the real e…
- rec:4edb7d36 decision, open: `Quote` keeps its docstring as the one place its behaviour is describe…
- rec:db5ae83e decision, open: New optional parameters of `Ledger.record_sale` are keyword-only (afte…
- … and 192 more
