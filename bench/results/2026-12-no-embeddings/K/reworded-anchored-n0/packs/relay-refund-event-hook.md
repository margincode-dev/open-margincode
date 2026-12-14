## Task
# relay-refund-event · relay-refund-event · open
Goal: Support refunds. Add `Workflow.refund(...)`, taking a purchase and a date, for paid purchases only (ValidationError otherwise): it moves the purchase to a new REFUNDED status and announces the refund on the message bus with the sum refunded (the purchase's total), so the bookkeeping side can enter it.
Workspace: /home/op/bench-work/nb-k/ws/bfp3c4a-relay-refund-event-av-1/relay-refund-event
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
- rec:4589788d attempt, open: Splitting Money by multiplying with 1/n (total.times(Decimal(1) / n)) drops or adds cents, so the parts stop adding up to the total. Money.allocate(n) splits exactly.
  anchors: tallyho/money.py:Money.allocate
- rec:b95f27ce decision, open: Errors about customer data must not echo the rejected value: they are…

## Code
- sym:8107 Workflow.place (tallyho/workflow.py:35-39)
- sym:8106 Workflow._move (tallyho/workflow.py:29-33)
- sym:7976 ValidationError (tallyho/errors.py:8-17)
  class ValidationError(TallyError):
- sym:7992 OrderStatus (tallyho/models.py:14-19)
- sym:8000 Order (tallyho/models.py:64-109)
- sym:8104 Workflow (tallyho/workflow.py:23-50)
- sym:8108 Workflow.pay (tallyho/workflow.py:41-44)
- sym:8103 _ALLOWED (tallyho/workflow.py:14-20)
- sym:7975 TallyError (tallyho/errors.py:4-5)
- sym:7988 Ledger.post (tallyho/ledger.py:28-35)
- sym:7994 Product.__post_init__ (tallyho/models.py:30-35)

---
tokens: 708/800
omitted 40 lower-ranked items (expand an id for detail):
- tallyho/workflow.py
- tests/test_models.py
- tallyho/events.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- rec:b79c9721 attempt, open: Currencies have different minor units (JPY 0 decimals, KWD 3). A fixed…
- rec:c2917a20 decision, open: A refund is booked as the exact reverse of the sale: the same three ac…
- rec:eee45547 decision, open: Product slugs are the slugified SKU and name together: MUG-1 "Blue mug…
- sym:8002 Order.add (tallyho/models.py:76-84)
- … and 32 more
