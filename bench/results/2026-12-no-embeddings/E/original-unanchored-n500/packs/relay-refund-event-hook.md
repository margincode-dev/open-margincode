## Task
# relay-refund-event · relay-refund-event · open
Goal: Support refunds. Add `Workflow.refund(order, on)` for paid orders only (ValidationError otherwise): it moves the order to a new REFUNDED status and publishes an `order.refunded` event with the refunded amount (the order's total), so the accounting service can book it.
Workspace: /home/op/bench-work/nb-e/ws/bfp59a9-relay-refund-event-av-1/relay-refund-event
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
- rec:11eefeb6 decision, open: Event payloads carry money as integer minor units plus the currency code: {"id": ..., "amount_minor": 4681, "currency": "USD"}. Never decimals or strings; consumers are in other languages.
- rec:541a1525 decision, open: A refund is booked as the exact reverse of the sale: the same three ac…
- rec:93c92338 decision, open: New optional parameters of `ValidationError` are keyword-only (after *…

## Code
- sym:6446 Workflow._move (tallyho/workflow.py:29-33)
- sym:6448 Workflow.pay (tallyho/workflow.py:41-44)
- sym:6447 Workflow.place (tallyho/workflow.py:35-39)
- sym:6340 Order (tallyho/models.py:64-109)
  class Order:
- sym:6444 Workflow (tallyho/workflow.py:23-50)
  class Workflow:
- sym:6443 _ALLOWED (tallyho/workflow.py:14-20)
- sym:6332 OrderStatus (tallyho/models.py:14-19)
- sym:6449 Workflow.ship (tallyho/workflow.py:46-47)
- sym:6343 Order.remove (tallyho/models.py:86-89)
- sym:6450 Workflow.cancel (tallyho/workflow.py:49-50)

---
tokens: 713/800
omitted 254 lower-ranked items (expand an id for detail):
- tallyho/report/csv_export.py
- tallyho/store/base.py
- tallyho/store/jsonfile.py
- tallyho/store/memory.py
- tallyho/validate.py
- tallyho/workflow.py
- tests/test_models.py
- tests/test_pricing.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- rec:c0804849 attempt, open: Wrapping `ValidationError` in a bare try/except with a retry loop hid…
- rec:346a8869 attempt, open: Caching what `Order` returns in a module-level dict broke tests that e…
- rec:bd71e09a attempt, open: Tried calling `Repository.order` twice to force a refresh; the second…
- … and 242 more
