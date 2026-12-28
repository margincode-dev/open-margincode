## Task
# relay-refund-event · relay-refund-event · open
Goal: Support refunds. Add `Workflow.refund(order, on)` for paid orders only (ValidationError otherwise): it moves the order to a new REFUNDED status and publishes an `order.refunded` event with the refunded amount (the order's total), so the accounting service can book it.
Workspace: /home/op/bench-work/nb-e/ws/bfp50fc-relay-refund-event-av-1/relay-refund-event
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
- rec:8110c967 attempt, open: Splitting Money by multiplying with 1/n (total.times(Decimal(1) / n)) drops or adds cents, so the parts stop adding up to the total. Money.allocate(n) splits exactly.
  anchors: tallyho/money.py:Money.allocate
- rec:bda9bc42 note, open: `ValidationError.__str__` reads files as UTF-8 explicitly; the platform default encoding differs on the Windows build agents.
  anchors: tallyho/errors.py:ValidationError.__str__

## Code
- sym:3020 Order (tallyho/models.py:64-109)
  class Order:
- sym:3023 Order.remove (tallyho/models.py:86-89)
- sym:3012 OrderStatus (tallyho/models.py:14-19)
- sym:3022 Order.add (tallyho/models.py:76-84)
- sym:3126 Workflow._move (tallyho/workflow.py:29-33)
- sym:3128 Workflow.pay (tallyho/workflow.py:41-44)
- sym:3127 Workflow.place (tallyho/workflow.py:35-39)
- sym:3084 Repository._order_from_record (tallyho/repository.py:61-70)
- sym:2996 ValidationError (tallyho/errors.py:8-17)
- sym:3134 order (tests/conftest.py:22-26)

---
tokens: 712/800
omitted 252 lower-ranked items (expand an id for detail):
- tallyho/report/csv_export.py
- tallyho/store/base.py
- tallyho/store/jsonfile.py
- tallyho/store/memory.py
- tallyho/validate.py
- tallyho/workflow.py
- tests/test_pricing.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- rec:763a15eb attempt, open: Wrapping `ValidationError` in a bare try/except with a retry loop hid…
- rec:0819c24f attempt, open: Caching what `Order` returns in a module-level dict broke tests that e…
- rec:73fd5bcb attempt, open: Tried calling `Repository.order` twice to force a refresh; the second…
- … and 241 more
