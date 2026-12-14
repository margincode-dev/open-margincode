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
- rec:e3bf1c0b attempt, open: Splitting Money by multiplying with 1/n (total.times(Decimal(1) / n)) drops or adds cents, so the parts stop adding up to the total. Money.allocate(n) splits exactly.
  anchors: tallyho/money.py:Money.allocate
- rec:fbeb880d decision, open: Errors about customer data must not echo the rejected value: they are…

## Code
- sym:1360 Order (tallyho/models.py:64-109)
  class Order:
- sym:1466 Workflow._move (tallyho/workflow.py:29-33)
- sym:1468 Workflow.pay (tallyho/workflow.py:41-44)
- sym:1467 Workflow.place (tallyho/workflow.py:35-39)
- sym:1363 Order.remove (tallyho/models.py:86-89)
- sym:1336 ValidationError (tallyho/errors.py:8-17)
  class ValidationError(TallyError):
- sym:1423 Repository.order (tallyho/repository.py:57-59)
- sym:1464 Workflow (tallyho/workflow.py:23-50)
- sym:1463 _ALLOWED (tallyho/workflow.py:14-20)
- sym:1352 OrderStatus (tallyho/models.py:14-19)
- sym:1335 TallyError (tallyho/errors.py:4-5)

---
tokens: 725/800
omitted 47 lower-ranked items (expand an id for detail):
- tallyho/report/csv_export.py
- tallyho/store/base.py
- tallyho/store/jsonfile.py
- tallyho/store/memory.py
- tallyho/validate.py
- tallyho/workflow.py
- tests/test_pricing.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- rec:eddcf174 attempt, open: Taxing each line separately (taxes.tax per line) and rounding per line…
- rec:3fa84d19 decision, open: Order ids are "o" plus a six-digit zero-padded sequence (o000001, o000…
- rec:671dc75b decision, open: Product slugs are the slugified SKU and name together: MUG-1 "Blue mug…
- … and 36 more
