## Task
# relay-refund-event · relay-refund-event · open
Goal: Support refunds. Add `Workflow.refund(...)`, taking a purchase and a date, for paid purchases only (ValidationError otherwise): it moves the purchase to a new REFUNDED status and announces the refund on the message bus with the sum refunded (the purchase's total), so the bookkeeping side can enter it.
Workspace: /home/op/bench-work/nb-e/ws/bfp66f5-relay-refund-event-av-1/relay-refund-event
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
- rec:dda0c413 decision, open: A refund is booked as the exact reverse of the sale: the same three accounts with debit and credit swapped, memo "refund <order_id>", so reports pair a sale and its refund by id.
- rec:2aaffb1b attempt, open: Splitting Money by multiplying with 1/n (total.times(Decimal(1) / n))…
- rec:4cd3d754 intent, open: Earlier work on this code

## Code
- sym:11427 Workflow.place (tallyho/workflow.py:35-39)
  def place(self, order: Order, on: date) -> None:
- sym:11426 Workflow._move (tallyho/workflow.py:29-33)
- sym:11424 Workflow (tallyho/workflow.py:23-50)
- sym:11423 _ALLOWED (tallyho/workflow.py:14-20)
- sym:11428 Workflow.pay (tallyho/workflow.py:41-44)
- sym:11296 ValidationError (tallyho/errors.py:8-17)
- sym:11312 OrderStatus (tallyho/models.py:14-19)
- sym:11320 Order (tallyho/models.py:64-109)
- sym:11309 Ledger.record_sale (tallyho/ledger.py:37-44)
- sym:11322 Order.add (tallyho/models.py:76-84)

---
tokens: 721/800
omitted 48 lower-ranked items (expand an id for detail):
- tallyho/workflow.py
- tests/test_models.py
- tallyho/events.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- rec:82aac39f attempt, open: Taxing each line separately (taxes.tax per line) and rounding per line…
- rec:39a54eaf attempt, open: CouponBook stores codes as code.upper() and get() looks them up with c…
- rec:de4d5660 attempt, open: list_page never returns more than max_page_size (100) records, whateve…
- rec:3911e6c5 attempt, open: Currencies have different minor units (JPY 0 decimals, KWD 3). A fixed…
- … and 40 more
