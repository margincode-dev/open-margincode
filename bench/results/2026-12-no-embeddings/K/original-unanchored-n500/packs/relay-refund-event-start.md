## Task
# relay-refund-event · relay-refund-event · open
Goal: Support refunds. Add `Workflow.refund(order, on)` for paid orders only (ValidationError otherwise): it moves the order to a new REFUNDED status and publishes an `order.refunded` event with the refunded amount (the order's total), so the accounting service can book it.
Workspace: /home/op/bench-work/nb-k/ws/bfp3817-relay-refund-event-av-1/relay-refund-event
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
- rec:14ef2e3b note, open: `ValidationError.__str__` reads files as UTF-8 explicitly; the platform default encoding differs on the Windows build agents.
  anchors: tallyho/errors.py:ValidationError.__str__
- rec:bd3f08e2 note, open: Benchmarks for `ValidationError` are in a separate, manual job; the unit tests must not depend on timing.
  anchors: tallyho/errors.py:ValidationError

## Code
- sym:6340 Order (tallyho/models.py:64-109)
  class Order:
- sym:6446 Workflow._move (tallyho/workflow.py:29-33)
  def _move(self, order: Order, to: OrderStatus) -> None:
- sym:6448 Workflow.pay (tallyho/workflow.py:41-44)
- sym:6447 Workflow.place (tallyho/workflow.py:35-39)
- sym:6343 Order.remove (tallyho/models.py:86-89)
- sym:6316 ValidationError (tallyho/errors.py:8-17)
- sym:6403 Repository.order (tallyho/repository.py:57-59)
- sym:6444 Workflow (tallyho/workflow.py:23-50)
- sym:6443 _ALLOWED (tallyho/workflow.py:14-20)
- sym:6332 OrderStatus (tallyho/models.py:14-19)

---
tokens: 712/800
omitted 244 lower-ranked items (expand an id for detail):
- tallyho/report/csv_export.py
- tallyho/store/base.py
- tallyho/store/jsonfile.py
- tallyho/store/memory.py
- tallyho/validate.py
- tallyho/workflow.py
- tests/test_pricing.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- rec:a238185f attempt, open: Wrapping `ValidationError` in a bare try/except with a retry loop hid…
- rec:198b4edc attempt, open: Caching what `Order` returns in a module-level dict broke tests that e…
- rec:94e6a116 attempt, open: Tried calling `Repository.order` twice to force a refresh; the second…
- … and 233 more
