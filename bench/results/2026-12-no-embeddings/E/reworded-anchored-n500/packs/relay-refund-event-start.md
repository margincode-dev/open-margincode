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
- rec:c5215e4c attempt, open: Splitting Money by multiplying with 1/n (total.times(Decimal(1) / n)) drops or adds cents, so the parts stop adding up to the total. Money.allocate(n) splits exactly.
  anchors: tallyho/money.py:Money.allocate
- rec:8ebf5d40 note, open: Deprecation warnings from `EventBus.publish` are turned into errors in…

## Code
- sym:9660 Order (tallyho/models.py:64-109)
  class Order:
- sym:9652 OrderStatus (tallyho/models.py:14-19)
  class OrderStatus(str, Enum):
- sym:9662 Order.add (tallyho/models.py:76-84)
- sym:9767 Workflow.place (tallyho/workflow.py:35-39)
- sym:9766 Workflow._move (tallyho/workflow.py:29-33)
- sym:9636 ValidationError (tallyho/errors.py:8-17)
  class ValidationError(TallyError):
- sym:9649 Ledger.record_sale (tallyho/ledger.py:37-44)
- sym:9764 Workflow (tallyho/workflow.py:23-50)
- sym:9768 Workflow.pay (tallyho/workflow.py:41-44)
- sym:9763 _ALLOWED (tallyho/workflow.py:14-20)

---
tokens: 702/800
omitted 173 lower-ranked items (expand an id for detail):
- tallyho/workflow.py
- tallyho/events.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- rec:c038422e attempt, open: Wrapping `ValidationError` in a bare try/except with a retry loop hid…
- rec:d4d01f6f decision, open: New optional parameters of `ValidationError` are keyword-only (after *…
- rec:46184e90 note, open: Benchmarks for `ValidationError` are in a separate, manual job; the un…
- rec:a81e3044 attempt, open: Adding type: ignore comments around `check_email` to quiet the checker…
- … and 166 more
