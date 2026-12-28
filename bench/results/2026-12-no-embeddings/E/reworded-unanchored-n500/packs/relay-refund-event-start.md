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
- rec:7127bf45 note, open: Deprecation warnings from `EventBus.publish` are turned into errors in CI (filterwarnings = error), so fix them when they appear.
  anchors: tallyho/events.py:EventBus.publish
- rec:db8196a8 note, open: `ValidationError.__str__` reads files as UTF-8 explicitly; the platfor…
- rec:9d50725e decision, open: New optional parameters of `ValidationError` are keyword-only (after *…

## Code
- sym:12980 Order (tallyho/models.py:64-109)
  class Order:
- sym:12972 OrderStatus (tallyho/models.py:14-19)
  class OrderStatus(str, Enum):
- sym:12982 Order.add (tallyho/models.py:76-84)
- sym:13087 Workflow.place (tallyho/workflow.py:35-39)
  def place(self, order: Order, on: date) -> None:
- sym:13086 Workflow._move (tallyho/workflow.py:29-33)
- sym:12956 ValidationError (tallyho/errors.py:8-17)
- sym:12969 Ledger.record_sale (tallyho/ledger.py:37-44)
- sym:13084 Workflow (tallyho/workflow.py:23-50)
  class Workflow:
- sym:13088 Workflow.pay (tallyho/workflow.py:41-44)

---
tokens: 714/800
omitted 169 lower-ranked items (expand an id for detail):
- tallyho/workflow.py
- tests/test_models.py
- tallyho/events.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- rec:46b852cd attempt, open: Wrapping `ValidationError` in a bare try/except with a retry loop hid…
- rec:9a269180 note, open: Benchmarks for `ValidationError` are in a separate, manual job; the un…
- rec:0ce42fbc attempt, open: Adding type: ignore comments around `check_email` to quiet the checker…
- rec:1bbce66d attempt, open: Wrapping `Money.allocate` in a bare try/except with a retry loop hid t…
- … and 161 more
