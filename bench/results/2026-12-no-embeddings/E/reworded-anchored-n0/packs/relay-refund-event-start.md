## Task
# relay-refund-event · relay-refund-event · open
Goal: Support refunds. Add `Workflow.refund(...)`, taking a purchase and a date, for paid purchases only (ValidationError otherwise): it moves the purchase to a new REFUNDED status and announces the refund on the message bus with the sum refunded (the purchase's total), so the bookkeeping side can enter it.
Workspace: /home/op/bench-work/nb-e/ws/bfp5e2c-relay-refund-event-av-1/relay-refund-event
Changed (0): nothing yet

## Map
- tallyho/errors.py
- tallyho/ledger.py
- tallyho/models.py
- tallyho/money.py
- tallyho/pricing/coupons.py
- tallyho/pricing/discounts.py
- tallyho/store/jsonfile.py
- tallyho/store/memory.py
- tallyho/validate.py

## Decisions & dead ends
Claims by earlier agents: check against the code; correct wrong ones with `av record --supersedes rec:…`
- rec:7ffe0c32 attempt, open: Splitting Money by multiplying with 1/n (total.times(Decimal(1) / n)) drops or adds cents, so the parts stop adding up to the total. Money.allocate(n) splits exactly.
  anchors: tallyho/money.py:Money.allocate
- rec:a556de29 decision, open: Errors about customer data must not echo the rejected value: they are…

## Code
- sym:8000 Order (tallyho/models.py:64-109)
  class Order:
- sym:7992 OrderStatus (tallyho/models.py:14-19)
  class OrderStatus(str, Enum):
- sym:8107 Workflow.place (tallyho/workflow.py:35-39)
- sym:8106 Workflow._move (tallyho/workflow.py:29-33)
- sym:7976 ValidationError (tallyho/errors.py:8-17)
- sym:7989 Ledger.record_sale (tallyho/ledger.py:37-44)
- sym:7997 OrderLine (tallyho/models.py:51-60)
- sym:7986 Entry (tallyho/ledger.py:15-20)
- sym:8104 Workflow (tallyho/workflow.py:23-50)
- sym:8108 Workflow.pay (tallyho/workflow.py:41-44)
- sym:7982 EventBus (tallyho/events.py:11-22)

---
tokens: 710/800
omitted 43 lower-ranked items (expand an id for detail):
- tallyho/workflow.py
- tests/test_models.py
- tallyho/events.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- rec:13dfaedd attempt, open: Currencies have different minor units (JPY 0 decimals, KWD 3). A fixed…
- rec:8c5abccf decision, open: A refund is booked as the exact reverse of the sale: the same three ac…
- rec:33198dfa decision, open: Product slugs are the slugified SKU and name together: MUG-1 "Blue mug…
- sym:8103 _ALLOWED (tallyho/workflow.py:14-20)
- … and 35 more
