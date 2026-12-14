## Task
# relay-refund-event · relay-refund-event · open
Goal: Support refunds. Add `Workflow.refund(...)`, taking a purchase and a date, for paid purchases only (ValidationError otherwise): it moves the purchase to a new REFUNDED status and announces the refund on the message bus with the sum refunded (the purchase's total), so the bookkeeping side can enter it.
Workspace: /home/op/bench-work/nb-e/ws/bfp6277-relay-refund-event-av-1/relay-refund-event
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
- tests/test_models.py

## Decisions & dead ends
Claims by earlier agents: check against the code; correct wrong ones with `av record --supersedes rec:…`
- rec:14f292bd decision, open: A refund is booked as the exact reverse of the sale: the same three accounts with debit and credit swapped, memo "refund <order_id>", so reports pair a sale and its refund by id.
  anchors: tallyho/ledger.py:Ledger.record_sale
- rec:89f7f4db attempt, open: Adding type: ignore comments around `Workflow.pay` to quiet the checker hid a real Optional bug two callers up.
  anchors: tallyho/workflow.py:Workflow.pay

## Code
- sym:9767 Workflow.place (tallyho/workflow.py:35-39)
- sym:9766 Workflow._move (tallyho/workflow.py:29-33)
- sym:9764 Workflow (tallyho/workflow.py:23-50)
  class Workflow:
- sym:9763 _ALLOWED (tallyho/workflow.py:14-20)
- sym:9768 Workflow.pay (tallyho/workflow.py:41-44)
- sym:9636 ValidationError (tallyho/errors.py:8-17)
- sym:9652 OrderStatus (tallyho/models.py:14-19)
- sym:9660 Order (tallyho/models.py:64-109)
- sym:9649 Ledger.record_sale (tallyho/ledger.py:37-44)
- sym:9662 Order.add (tallyho/models.py:76-84)

---
tokens: 706/800
omitted 191 lower-ranked items (expand an id for detail):
- tallyho/workflow.py
- tallyho/events.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- rec:c038422e attempt, open: Wrapping `ValidationError` in a bare try/except with a retry loop hid…
- rec:d4d01f6f decision, open: New optional parameters of `ValidationError` are keyword-only (after *…
- rec:46184e90 note, open: Benchmarks for `ValidationError` are in a separate, manual job; the un…
- rec:f12d8abd attempt, open: Adding type: ignore comments around `Money.allocate` to quiet the chec…
- … and 184 more
