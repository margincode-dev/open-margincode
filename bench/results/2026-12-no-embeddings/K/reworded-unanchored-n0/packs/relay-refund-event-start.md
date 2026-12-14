## Task
# relay-refund-event · relay-refund-event · open
Goal: Support refunds. Add `Workflow.refund(...)`, taking a purchase and a date, for paid purchases only (ValidationError otherwise): it moves the purchase to a new REFUNDED status and announces the refund on the message bus with the sum refunded (the purchase's total), so the bookkeeping side can enter it.
Workspace: /home/op/bench-work/nb-k/ws/bfp448b-relay-refund-event-av-1/relay-refund-event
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
- tallyho/workflow.py

## Code
- sym:11427 Workflow.place (tallyho/workflow.py:35-39)
  def place(self, order: Order, on: date) -> None:
- sym:11426 Workflow._move (tallyho/workflow.py:29-33)
  def _move(self, order: Order, to: OrderStatus) -> None:
- sym:11296 ValidationError (tallyho/errors.py:8-17)
  class ValidationError(TallyError):
- sym:11312 OrderStatus (tallyho/models.py:14-19)
  class OrderStatus(str, Enum):
- sym:11320 Order (tallyho/models.py:64-109)
  class Order:
- sym:11424 Workflow (tallyho/workflow.py:23-50)
- sym:11428 Workflow.pay (tallyho/workflow.py:41-44)
- sym:11423 _ALLOWED (tallyho/workflow.py:14-20)
- sym:11295 TallyError (tallyho/errors.py:4-5)
- sym:11308 Ledger.post (tallyho/ledger.py:28-35)
- sym:11314 Product.__post_init__ (tallyho/models.py:30-35)
- sym:11322 Order.add (tallyho/models.py:76-84)
- sym:11323 Order.remove (tallyho/models.py:86-89)
- sym:11328 _exponent (tallyho/money.py:14-18)

---
tokens: 712/800
omitted 33 lower-ranked items (expand an id for detail):
- tests/test_models.py
- tallyho/events.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- sym:11337 Money.allocate (tallyho/money.py:63-68)
- sym:11344 Coupon.discount (tallyho/pricing/coupons.py:23-28)
- sym:11354 PercentDiscount.__post_init__ (tallyho/pricing/discounts.py:30-32)
- sym:11395 JsonFileStore._path (tallyho/store/jsonfile.py:20-23)
- sym:11398 JsonFileStore.put (tallyho/store/jsonfile.py:39-45)
- sym:11399 JsonFileStore.put_many (tallyho/store/jsonfile.py:47-54)
- … and 24 more
