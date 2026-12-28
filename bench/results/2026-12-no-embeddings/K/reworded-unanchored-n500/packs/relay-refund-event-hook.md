## Task
# relay-refund-event · relay-refund-event · open
Goal: Support refunds. Add `Workflow.refund(...)`, taking a purchase and a date, for paid purchases only (ValidationError otherwise): it moves the purchase to a new REFUNDED status and announces the refund on the message bus with the sum refunded (the purchase's total), so the bookkeeping side can enter it.
Workspace: /home/op/bench-work/nb-k/ws/bfp4899-relay-refund-event-av-1/relay-refund-event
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
- rec:e5ce2964 note, open: Deprecation warnings from `EventBus.publish` are turned into errors in CI (filterwarnings = error), so fix them when they appear.
  anchors: tallyho/events.py:EventBus.publish
- rec:3f05e1de note, open: `ValidationError.__str__` reads files as UTF-8 explicitly; the platform default encoding differs on the Windows build agents.
  anchors: tallyho/errors.py:ValidationError.__str__

## Code
- sym:13087 Workflow.place (tallyho/workflow.py:35-39)
  def place(self, order: Order, on: date) -> None:
- sym:13086 Workflow._move (tallyho/workflow.py:29-33)
- sym:12956 ValidationError (tallyho/errors.py:8-17)
- sym:12972 OrderStatus (tallyho/models.py:14-19)
- sym:12980 Order (tallyho/models.py:64-109)
- sym:13084 Workflow (tallyho/workflow.py:23-50)
- sym:13088 Workflow.pay (tallyho/workflow.py:41-44)
- sym:13083 _ALLOWED (tallyho/workflow.py:14-20)
- sym:12955 TallyError (tallyho/errors.py:4-5)
- sym:12960 NotFound (tallyho/errors.py:24-25)

---
tokens: 705/800
omitted 164 lower-ranked items (expand an id for detail):
- tallyho/workflow.py
- tallyho/events.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- rec:5a1ea656 attempt, open: Wrapping `ValidationError` in a bare try/except with a retry loop hid…
- rec:ae6bacbc decision, open: New optional parameters of `ValidationError` are keyword-only (after *…
- rec:efba9b90 note, open: Benchmarks for `ValidationError` are in a separate, manual job; the un…
- rec:6f02102c attempt, open: Adding type: ignore comments around `check_email` to quiet the checker…
- … and 157 more
