## Task
# relay-refund-event · relay-refund-event · open
Goal: Support refunds. Add `Workflow.refund(order, on)` for paid orders only (ValidationError otherwise): it moves the order to a new REFUNDED status and publishes an `order.refunded` event with the refunded amount (the order's total), so the accounting service can book it.
Workspace: /home/op/bench-work/nb-e/ws/bfp5586-relay-refund-event-av-1/relay-refund-event
Changed (0): nothing yet

## Map
- tallyho/errors.py
- tallyho/models.py
- tallyho/repository.py
- tests/conftest.py
- tallyho/ledger.py
- tallyho/money.py
- tallyho/pricing/coupons.py
- tallyho/pricing/discounts.py
- tallyho/pricing/quote.py
- tests/test_models.py

## Decisions & dead ends
Claims by earlier agents: check against the code; correct wrong ones with `av record --supersedes rec:…`
- rec:16979e0c decision, open: Event payloads carry money as integer minor units plus the currency code: {"id": ..., "amount_minor": 4681, "currency": "USD"}. Never decimals or strings; consumers are in other languages.
- rec:cde122c7 decision, open: A refund is booked as the exact reverse of the sale: the same three ac…
- rec:15428465 decision, open: Errors about customer data must not echo the rejected value: they are…

## Code
- sym:4786 Workflow._move (tallyho/workflow.py:29-33)
- sym:4788 Workflow.pay (tallyho/workflow.py:41-44)
- sym:4787 Workflow.place (tallyho/workflow.py:35-39)
- sym:4680 Order (tallyho/models.py:64-109)
  class Order:
- sym:4784 Workflow (tallyho/workflow.py:23-50)
  class Workflow:
- sym:4783 _ALLOWED (tallyho/workflow.py:14-20)
- sym:4672 OrderStatus (tallyho/models.py:14-19)
- sym:4789 Workflow.ship (tallyho/workflow.py:46-47)
- sym:4683 Order.remove (tallyho/models.py:86-89)
- sym:4790 Workflow.cancel (tallyho/workflow.py:49-50)

---
tokens: 722/800
omitted 53 lower-ranked items (expand an id for detail):
- tallyho/report/csv_export.py
- tallyho/store/base.py
- tallyho/store/jsonfile.py
- tallyho/store/memory.py
- tallyho/validate.py
- tallyho/workflow.py
- tests/test_pricing.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- rec:b36de8d4 attempt, open: Splitting Money by multiplying with 1/n (total.times(Decimal(1) / n))…
- rec:b1a6cfa5 attempt, open: Taxing each line separately (taxes.tax per line) and rounding per line…
- rec:4201ac3f attempt, open: list_page never returns more than max_page_size (100) records, whateve…
- … and 42 more
