## Task
# relay-customer-region · relay-customer-region · open
Goal: Customer regions are never checked, so typos such as "us-ca" end up in the store. Validate the region when a Customer is created and raise ValidationError (with field "region") for an invalid one.
Workspace: /home/op/bench-work/nb-k/ws/bfp3409-relay-customer-region-av-1/relay-customer-region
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
- sym:3618 check_region (tallyho/validate.py:24-26)
  def check_region(region: str) -> None:
- sym:3620 parse_quantity (tallyho/validate.py:34-42)
  def parse_quantity(text: str) -> int:
- sym:3616 check_sku (tallyho/validate.py:14-16)
  def check_sku(sku: str) -> None:
- sym:3617 check_email (tallyho/validate.py:19-21)
  def check_email(email: str) -> None:
- sym:3619 require_positive (tallyho/validate.py:29-31)
- sym:3512 Product.__post_init__ (tallyho/models.py:30-35)
- sym:3494 ValidationError (tallyho/errors.py:8-17)
- sym:3518 Order (tallyho/models.py:64-109)
  class Order:
- sym:3591 JsonFileStore (tallyho/store/jsonfile.py:14-72)
- sym:3493 TallyError (tallyho/errors.py:4-5)
- sym:3506 Ledger.post (tallyho/ledger.py:28-35)
- sym:3520 Order.add (tallyho/models.py:76-84)
- sym:3521 Order.remove (tallyho/models.py:86-89)
- sym:3526 _exponent (tallyho/money.py:14-18)
- sym:3535 Money.allocate (tallyho/money.py:63-68)

---
tokens: 710/800
omitted 29 lower-ranked items (expand an id for detail):
- tallyho/events.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- sym:3542 Coupon.discount (tallyho/pricing/coupons.py:23-28)
- sym:3552 PercentDiscount.__post_init__ (tallyho/pricing/discounts.py:30-32)
- sym:3593 JsonFileStore._path (tallyho/store/jsonfile.py:20-23)
- sym:3596 JsonFileStore.put (tallyho/store/jsonfile.py:39-45)
- sym:3597 JsonFileStore.put_many (tallyho/store/jsonfile.py:47-54)
- sym:3603 MemoryStore.put (tallyho/store/memory.py:18-26)
- … and 21 more
