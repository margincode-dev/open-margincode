## Task
# relay-refund-event · relay-refund-event · open
Goal: Support refunds. Add `Workflow.refund(order, on)` for paid orders only (ValidationError otherwise): it moves the order to a new REFUNDED status and publishes an `order.refunded` event with the refunded amount (the order's total), so the accounting service can book it.
Workspace: /home/op/bench-work/nb-k/ws/bfp3409-relay-refund-event-av-1/relay-refund-event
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
- sym:4786 Workflow._move (tallyho/workflow.py:29-33)
  def _move(self, order: Order, to: OrderStatus) -> None:
- sym:4788 Workflow.pay (tallyho/workflow.py:41-44)
  def pay(self, order: Order, on: date) -> None:
- sym:4787 Workflow.place (tallyho/workflow.py:35-39)
- sym:4683 Order.remove (tallyho/models.py:86-89)
- sym:4656 ValidationError (tallyho/errors.py:8-17)
- sym:4743 Repository.order (tallyho/repository.py:57-59)
- sym:4784 Workflow (tallyho/workflow.py:23-50)
  class Workflow:
- sym:4783 _ALLOWED (tallyho/workflow.py:14-20)
- sym:4672 OrderStatus (tallyho/models.py:14-19)
- sym:4655 TallyError (tallyho/errors.py:4-5)
- sym:4668 Ledger.post (tallyho/ledger.py:28-35)
- sym:4674 Product.__post_init__ (tallyho/models.py:30-35)
- sym:4682 Order.add (tallyho/models.py:76-84)
- sym:4745 Repository.orders (tallyho/repository.py:72-74)

---
tokens: 700/800
omitted 40 lower-ranked items (expand an id for detail):
- tallyho/store/base.py
- tallyho/store/jsonfile.py
- tallyho/store/memory.py
- tallyho/validate.py
- tallyho/workflow.py
- tests/test_models.py
- tests/test_pricing.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- sym:4688 _exponent (tallyho/money.py:14-18)
- sym:4697 Money.allocate (tallyho/money.py:63-68)
- sym:4704 Coupon.discount (tallyho/pricing/coupons.py:23-28)
- sym:4708 CouponBook.add (tallyho/pricing/coupons.py:46-47)
- … and 28 more
