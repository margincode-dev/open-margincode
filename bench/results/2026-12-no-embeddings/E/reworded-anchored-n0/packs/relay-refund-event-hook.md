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
- rec:8c5abccf decision, open: A refund is booked as the exact reverse of the sale: the same three accounts with debit and credit swapped, memo "refund <order_id>", so reports pair a sale and its refund by id.
  anchors: tallyho/ledger.py:Ledger.record_sale
- rec:7ffe0c32 attempt, open: Splitting Money by multiplying with 1/n (total.times(Decimal(1) / n))…
- rec:8b7e788b intent, open: Earlier work on this code

## Code
- sym:8107 Workflow.place (tallyho/workflow.py:35-39)
- sym:8106 Workflow._move (tallyho/workflow.py:29-33)
- sym:8104 Workflow (tallyho/workflow.py:23-50)
  class Workflow:
- sym:8103 _ALLOWED (tallyho/workflow.py:14-20)
  _ALLOWED = {
- sym:8108 Workflow.pay (tallyho/workflow.py:41-44)
- sym:7976 ValidationError (tallyho/errors.py:8-17)
- sym:7992 OrderStatus (tallyho/models.py:14-19)
- sym:8000 Order (tallyho/models.py:64-109)
  class Order:
- sym:7989 Ledger.record_sale (tallyho/ledger.py:37-44)

---
tokens: 710/800
omitted 49 lower-ranked items (expand an id for detail):
- tallyho/workflow.py
- tests/test_models.py
- tallyho/events.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- rec:a556de29 decision, open: Errors about customer data must not echo the rejected value: they are…
- rec:13dfaedd attempt, open: Currencies have different minor units (JPY 0 decimals, KWD 3). A fixed…
- rec:6a65c882 attempt, open: Taxing each line separately (taxes.tax per line) and rounding per line…
- rec:064e2a00 attempt, open: CouponBook stores codes as code.upper() and get() looks them up with c…
- … and 41 more
