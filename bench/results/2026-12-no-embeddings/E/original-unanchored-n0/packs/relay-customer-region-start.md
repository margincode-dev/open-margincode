## Task
# relay-customer-region · relay-customer-region · open
Goal: Customer regions are never checked, so typos such as "us-ca" end up in the store. Validate the region when a Customer is created and raise ValidationError (with field "region") for an invalid one.
Workspace: /home/op/bench-work/nb-e/ws/bfp5586-relay-customer-region-av-1/relay-customer-region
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
- tests/test_models.py

## Code
- sym:3512 Product.__post_init__ (tallyho/models.py:30-35)
  def __post_init__(self) -> None:
- sym:3518 Order (tallyho/models.py:64-109)
  class Order:
- sym:3618 check_region (tallyho/validate.py:24-26)
  def check_region(region: str) -> None:
- sym:3620 parse_quantity (tallyho/validate.py:34-42)
  def parse_quantity(text: str) -> int:
- sym:3616 check_sku (tallyho/validate.py:14-16)
  def check_sku(sku: str) -> None:
- sym:3617 check_email (tallyho/validate.py:19-21)
- sym:3619 require_positive (tallyho/validate.py:29-31)
- sym:3494 ValidationError (tallyho/errors.py:8-17)
- sym:3511 Product (tallyho/models.py:23-35)
  class Product:
- sym:3514 Customer.__post_init__ (tallyho/models.py:46-47)
- sym:3510 OrderStatus (tallyho/models.py:14-19)
- sym:3513 Customer (tallyho/models.py:39-47)
- sym:3491 Config (tallyho/config.py:15-20)
- sym:3591 JsonFileStore (tallyho/store/jsonfile.py:14-72)
- sym:3496 ValidationError.__str__ (tallyho/errors.py:15-17)

---
tokens: 711/800
omitted 32 lower-ranked items (expand an id for detail):
- tallyho/events.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- sym:3493 TallyError (tallyho/errors.py:4-5)
- sym:3506 Ledger.post (tallyho/ledger.py:28-35)
- sym:3520 Order.add (tallyho/models.py:76-84)
- sym:3521 Order.remove (tallyho/models.py:86-89)
- sym:3526 _exponent (tallyho/money.py:14-18)
- sym:3535 Money.allocate (tallyho/money.py:63-68)
- sym:3542 Coupon.discount (tallyho/pricing/coupons.py:23-28)
- … and 23 more
