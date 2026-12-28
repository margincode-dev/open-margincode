## Task
# relay-ledger-refund · relay-ledger-refund · open
Goal: Accounting needs refunds booked. Add `Ledger.record_refund(on, order_id, quote)`, which books the refund of a paid order whose sale was booked with record_sale.
Workspace: /home/op/bench-work/nb-e/ws/bfp50fc-relay-ledger-refund-av-1/relay-ledger-refund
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
- rec:d5fa4d27 decision, open: A refund is booked as the exact reverse of the sale: the same three accounts with debit and credit swapped, memo "refund <order_id>", so reports pair a sale and its refund by id.
  anchors: tallyho/ledger.py:Ledger.record_sale
- rec:7b0d9485 attempt, open: Tried calling `Ledger.record_sale` twice to force a refresh; the second call returned the same stale object and nothing updated.
  anchors: tallyho/ledger.py:Ledger.record_sale

## Code
- sym:2013 Ledger.record_sale (tallyho/ledger.py:37-44)
- sym:2011 Ledger (tallyho/ledger.py:24-53)
  class Ledger:
- sym:2132 Workflow.pay (tallyho/workflow.py:41-44)
- sym:2065 quote_order (tallyho/pricing/quote.py:30-53)
- sym:2063 Quote (tallyho/pricing/quote.py:16-27)
  class Quote:
- sym:2010 Entry (tallyho/ledger.py:15-20)
  class Entry:
- sym:2075 product_to_record (tallyho/repository.py:14-16)
- sym:2016 OrderStatus (tallyho/models.py:14-19)
- sym:2024 Order (tallyho/models.py:64-109)
- sym:2128 Workflow (tallyho/workflow.py:23-50)

---
tokens: 713/800
omitted 207 lower-ranked items (expand an id for detail):
- tallyho/report/csv_export.py
- tallyho/repository.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- rec:64e5f929 attempt, open: Caching what `Ledger.record_sale` returns in a module-level dict broke…
- rec:b09aca48 attempt, open: Moving the imports inside `Ledger.record_sale` to speed up start-up sa…
- rec:d4e7a1f6 attempt, open: Wrapping `Quote` in a bare try/except with a retry loop hid the real e…
- rec:2d098c6f decision, open: `Quote` keeps its docstring as the one place its behaviour is describe…
- … and 200 more
