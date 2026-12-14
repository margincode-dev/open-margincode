## Task
# relay-refund-event · relay-refund-event · open
Goal: Support refunds. Add `Workflow.refund(...)`, taking a purchase and a date, for paid purchases only (ValidationError otherwise): it moves the purchase to a new REFUNDED status and announces the refund on the message bus with the sum refunded (the purchase's total), so the bookkeeping side can enter it.
Workspace: /home/op/bench-work/nb-e/ws/bfp6b19-relay-refund-event-av-1/relay-refund-event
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
- rec:1ef28f7f decision, open: A refund is booked as the exact reverse of the sale: the same three accounts with debit and credit swapped, memo "refund <order_id>", so reports pair a sale and its refund by id.
- rec:1c097f63 attempt, open: Adding type: ignore comments around `Workflow.pay` to quiet the checker hid a real Optional bug two callers up.
  anchors: tallyho/workflow.py:Workflow.pay
- rec:9d50725e decision, open: New optional parameters of `ValidationError` are keyword-only (after *…

## Code
- sym:13087 Workflow.place (tallyho/workflow.py:35-39)
- sym:13086 Workflow._move (tallyho/workflow.py:29-33)
- sym:13084 Workflow (tallyho/workflow.py:23-50)
  class Workflow:
- sym:13083 _ALLOWED (tallyho/workflow.py:14-20)
  _ALLOWED = {
- sym:13088 Workflow.pay (tallyho/workflow.py:41-44)
- sym:12956 ValidationError (tallyho/errors.py:8-17)
- sym:12972 OrderStatus (tallyho/models.py:14-19)
- sym:12980 Order (tallyho/models.py:64-109)
- sym:12969 Ledger.record_sale (tallyho/ledger.py:37-44)

---
tokens: 710/800
omitted 188 lower-ranked items (expand an id for detail):
- tallyho/workflow.py
- tests/test_models.py
- tallyho/events.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- rec:46b852cd attempt, open: Wrapping `ValidationError` in a bare try/except with a retry loop hid…
- rec:9a269180 note, open: Benchmarks for `ValidationError` are in a separate, manual job; the un…
- rec:e9c1afb2 attempt, open: Adding type: ignore comments around `Money.allocate` to quiet the chec…
- rec:c087b8e0 attempt, open: Adding type: ignore comments around the `workflow` module to quiet the…
- … and 180 more
