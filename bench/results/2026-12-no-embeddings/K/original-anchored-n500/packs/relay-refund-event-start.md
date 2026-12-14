## Task
# relay-refund-event · relay-refund-event · open
Goal: Support refunds. Add `Workflow.refund(order, on)` for paid orders only (ValidationError otherwise): it moves the order to a new REFUNDED status and publishes an `order.refunded` event with the refunded amount (the order's total), so the accounting service can book it.
Workspace: /home/op/bench-work/nb-k/ws/bfp2fd6-relay-refund-event-av-1/relay-refund-event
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

## Decisions & dead ends
Claims by earlier agents: check against the code; correct wrong ones with `av record --supersedes rec:…`
- rec:be45e768 attempt, open: Splitting Money by multiplying with 1/n (total.times(Decimal(1) / n)) drops or adds cents, so the parts stop adding up to the total. Money.allocate(n) splits exactly.
  anchors: tallyho/money.py:Money.allocate
- rec:f22b7ab4 note, open: `ValidationError.__str__` reads files as UTF-8 explicitly; the platform default encoding differs on the Windows build agents.
  anchors: tallyho/errors.py:ValidationError.__str__

## Code
- sym:3020 Order (tallyho/models.py:64-109)
  class Order:
- sym:3126 Workflow._move (tallyho/workflow.py:29-33)
- sym:3128 Workflow.pay (tallyho/workflow.py:41-44)
- sym:3127 Workflow.place (tallyho/workflow.py:35-39)
- sym:3023 Order.remove (tallyho/models.py:86-89)
- sym:2996 ValidationError (tallyho/errors.py:8-17)
  class ValidationError(TallyError):
- sym:3083 Repository.order (tallyho/repository.py:57-59)
- sym:3124 Workflow (tallyho/workflow.py:23-50)
- sym:3123 _ALLOWED (tallyho/workflow.py:14-20)
- sym:3012 OrderStatus (tallyho/models.py:14-19)

---
tokens: 721/800
omitted 250 lower-ranked items (expand an id for detail):
- tallyho/report/csv_export.py
- tallyho/store/base.py
- tallyho/store/jsonfile.py
- tallyho/store/memory.py
- tallyho/validate.py
- tallyho/workflow.py
- tests/test_models.py
- tests/test_pricing.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- rec:eb9f8b55 attempt, open: Wrapping `ValidationError` in a bare try/except with a retry loop hid…
- rec:91569ace attempt, open: Caching what `Order` returns in a module-level dict broke tests that e…
- rec:48556a9b attempt, open: Tried calling `Repository.order` twice to force a refresh; the second…
- … and 238 more
