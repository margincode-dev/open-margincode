## Task
# relay-refund-event · relay-refund-event · open
Goal: Support refunds. Add `Workflow.refund(order, on)` for paid orders only (ValidationError otherwise): it moves the order to a new REFUNDED status and publishes an `order.refunded` event with the refunded amount (the order's total), so the accounting service can book it.
Workspace: /home/op/bench-work/nb-e/ws/bfp5586-relay-refund-event-av-1/relay-refund-event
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
- tallyho/report/csv_export.py

## Code
- sym:4680 Order (tallyho/models.py:64-109)
  class Order:
- sym:4672 OrderStatus (tallyho/models.py:14-19)
  class OrderStatus(str, Enum):
- sym:4786 Workflow._move (tallyho/workflow.py:29-33)
  def _move(self, order: Order, to: OrderStatus) -> None:
- sym:4788 Workflow.pay (tallyho/workflow.py:41-44)
- sym:4787 Workflow.place (tallyho/workflow.py:35-39)
- sym:4674 Product.__post_init__ (tallyho/models.py:30-35)
  def __post_init__(self) -> None:
- sym:4683 Order.remove (tallyho/models.py:86-89)
- sym:4656 ValidationError (tallyho/errors.py:8-17)
- sym:4743 Repository.order (tallyho/repository.py:57-59)
- sym:4784 Workflow (tallyho/workflow.py:23-50)
- sym:4783 _ALLOWED (tallyho/workflow.py:14-20)
- sym:4669 Ledger.record_sale (tallyho/ledger.py:37-44)
- sym:4677 OrderLine (tallyho/models.py:51-60)
- sym:4667 Ledger (tallyho/ledger.py:24-53)
- sym:4682 Order.add (tallyho/models.py:76-84)

---
tokens: 714/800
omitted 45 lower-ranked items (expand an id for detail):
- tallyho/store/base.py
- tallyho/store/jsonfile.py
- tallyho/store/memory.py
- tallyho/validate.py
- tallyho/workflow.py
- tests/test_models.py
- tests/test_pricing.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- sym:4676 Customer.__post_init__ (tallyho/models.py:46-47)
- sym:4679 OrderLine.subtotal (tallyho/models.py:59-60)
- sym:4655 TallyError (tallyho/errors.py:4-5)
- sym:4668 Ledger.post (tallyho/ledger.py:28-35)
- sym:4688 _exponent (tallyho/money.py:14-18)
- … and 32 more
