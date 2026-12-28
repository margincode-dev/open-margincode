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
- rec:bcf2ea26 decision, open: Event payloads carry money as integer minor units plus the currency code: {"id": ..., "amount_minor": 4681, "currency": "USD"}. Never decimals or strings; consumers are in other languages.
  anchors: tallyho/workflow.py:Workflow
- rec:b1dc0142 decision, open: A refund is booked as the exact reverse of the sale: the same three ac…
- rec:fea0cfee decision, open: New optional parameters of `ValidationError` are keyword-only (after *…

## Code
- sym:3126 Workflow._move (tallyho/workflow.py:29-33)
- sym:3128 Workflow.pay (tallyho/workflow.py:41-44)
- sym:3127 Workflow.place (tallyho/workflow.py:35-39)
- sym:3020 Order (tallyho/models.py:64-109)
- sym:3124 Workflow (tallyho/workflow.py:23-50)
- sym:3123 _ALLOWED (tallyho/workflow.py:14-20)
- sym:3012 OrderStatus (tallyho/models.py:14-19)
- sym:3129 Workflow.ship (tallyho/workflow.py:46-47)
- sym:3023 Order.remove (tallyho/models.py:86-89)
- sym:2996 ValidationError (tallyho/errors.py:8-17)

---
tokens: 715/800
omitted 258 lower-ranked items (expand an id for detail):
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
- … and 247 more
