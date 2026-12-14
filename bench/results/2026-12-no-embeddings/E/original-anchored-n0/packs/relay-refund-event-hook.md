## Task
# relay-refund-event · relay-refund-event · open
Goal: Support refunds. Add `Workflow.refund(order, on)` for paid orders only (ValidationError otherwise): it moves the order to a new REFUNDED status and publishes an `order.refunded` event with the refunded amount (the order's total), so the accounting service can book it.
Workspace: /home/op/bench-work/nb-e/ws/bfp4ccd-relay-refund-event-av-1/relay-refund-event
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
- rec:6f60068f decision, open: Event payloads carry money as integer minor units plus the currency code: {"id": ..., "amount_minor": 4681, "currency": "USD"}. Never decimals or strings; consumers are in other languages.
  anchors: tallyho/workflow.py:Workflow
- rec:22906940 decision, open: A refund is booked as the exact reverse of the sale: the same three ac…
- rec:eddcf174 attempt, open: Taxing each line separately (taxes.tax per line) and rounding per line…

## Code
- sym:1466 Workflow._move (tallyho/workflow.py:29-33)
- sym:1468 Workflow.pay (tallyho/workflow.py:41-44)
  def pay(self, order: Order, on: date) -> None:
- sym:1467 Workflow.place (tallyho/workflow.py:35-39)
- sym:1360 Order (tallyho/models.py:64-109)
- sym:1464 Workflow (tallyho/workflow.py:23-50)
- sym:1463 _ALLOWED (tallyho/workflow.py:14-20)
- sym:1352 OrderStatus (tallyho/models.py:14-19)
- sym:1469 Workflow.ship (tallyho/workflow.py:46-47)
- sym:1363 Order.remove (tallyho/models.py:86-89)

---
tokens: 719/800
omitted 54 lower-ranked items (expand an id for detail):
- tallyho/report/csv_export.py
- tallyho/store/base.py
- tallyho/store/jsonfile.py
- tallyho/store/memory.py
- tallyho/validate.py
- tallyho/workflow.py
- tests/test_pricing.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- rec:e3bf1c0b attempt, open: Splitting Money by multiplying with 1/n (total.times(Decimal(1) / n))…
- rec:fbeb880d decision, open: Errors about customer data must not echo the rejected value: they are…
- rec:c100e8bf attempt, open: list_page never returns more than max_page_size (100) records, whateve…
- … and 43 more
