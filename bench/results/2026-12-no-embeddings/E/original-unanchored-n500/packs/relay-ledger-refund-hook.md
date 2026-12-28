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
- rec:6512a981 decision, open: A refund is booked as the exact reverse of the sale: the same three accounts with debit and credit swapped, memo "refund <order_id>", so reports pair a sale and its refund by id.
- rec:bfdb9b63 attempt, open: Tried calling `Ledger.record_sale` twice to force a refresh; the secon…
- rec:9452391e decision, open: `Quote` keeps its docstring as the one place its behaviour is described; the README only links to it.
  anchors: tallyho/pricing/quote.py:Quote

## Code
- sym:5333 Ledger.record_sale (tallyho/ledger.py:37-44)
- sym:5452 Workflow.pay (tallyho/workflow.py:41-44)
- sym:5448 Workflow (tallyho/workflow.py:23-50)
- sym:5331 Ledger (tallyho/ledger.py:24-53)
- sym:5385 quote_order (tallyho/pricing/quote.py:30-53)
- sym:5383 Quote (tallyho/pricing/quote.py:16-27)
- sym:5330 Entry (tallyho/ledger.py:15-20)
- sym:5336 OrderStatus (tallyho/models.py:14-19)
- sym:5395 product_to_record (tallyho/repository.py:14-16)
- sym:5408 Repository._order_from_record (tallyho/repository.py:61-70)

---
tokens: 714/800
omitted 212 lower-ranked items (expand an id for detail):
- tallyho/pricing/discounts.py
- tallyho/repository.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- rec:458e5017 attempt, open: Caching what `Ledger.record_sale` returns in a module-level dict broke…
- rec:8f6c28ef attempt, open: Moving the imports inside `Ledger.record_sale` to speed up start-up sa…
- rec:ba1d362c decision, open: `Ledger.record_sale` keeps its docstring as the one place its behaviou…
- rec:770a4cbe decision, open: New optional parameters of `Ledger.record_sale` are keyword-only (afte…
- … and 205 more
