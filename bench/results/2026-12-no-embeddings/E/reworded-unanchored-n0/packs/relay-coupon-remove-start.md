## Task
# relay-coupon-remove · relay-coupon-remove · open
Goal: Shops need to withdraw discount vouchers. Give the voucher register a `remove(...)` method: afterwards looking that voucher up finds nothing, and withdrawing one it never held is a no-op.
Workspace: /home/op/bench-work/nb-e/ws/bfp66f5-relay-coupon-remove-av-1/relay-coupon-remove
Changed (0): nothing yet

## Map
- tallyho/models.py
- tallyho/errors.py
- tallyho/pricing/quote.py
- tallyho/repository.py
- tallyho/store/memory.py
- tallyho/ledger.py
- tallyho/money.py
- tallyho/pricing/coupons.py
- tallyho/pricing/discounts.py
- tallyho/pricing/tax.py
- tallyho/report/table.py

## Code
- sym:9995 Order.remove (tallyho/models.py:86-89)
  def remove(self, sku: str) -> None:
- sym:9984 OrderStatus (tallyho/models.py:14-19)
  class OrderStatus(str, Enum):
- sym:10079 MemoryStore.delete (tallyho/store/memory.py:34-37)
  def delete(self, collection: str, record_id: str) -> None:
- sym:10016 Coupon.discount (tallyho/pricing/coupons.py:23-28)
- sym:9992 Order (tallyho/models.py:64-109)
  class Order:
- sym:9981 Ledger.record_sale (tallyho/ledger.py:37-44)
- sym:10030 apply_discounts (tallyho/pricing/discounts.py:46-67)
- sym:9988 Customer.__post_init__ (tallyho/models.py:46-47)
- sym:9978 Entry (tallyho/ledger.py:15-20)
- sym:10062 RecordStore.delete (tallyho/store/base.py:32-33)
- sym:9979 Ledger (tallyho/ledger.py:24-53)
- sym:10028 FixedDiscount (tallyho/pricing/discounts.py:39-43)
- sym:9989 OrderLine (tallyho/models.py:51-60)
- sym:9965 Config (tallyho/config.py:15-20)
- sym:10023 Discount (tallyho/pricing/discounts.py:17-23)

---
tokens: 698/800
omitted 42 lower-ranked items (expand an id for detail):
- tallyho/store/base.py
- tallyho/store/jsonfile.py
- tallyho/validate.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- sym:9968 ValidationError (tallyho/errors.py:8-17)
- sym:10032 Quote.lines (tallyho/pricing/quote.py:23-27)
- sym:10050 Repository.product (tallyho/repository.py:41-42)
- sym:9967 TallyError (tallyho/errors.py:4-5)
- sym:9980 Ledger.post (tallyho/ledger.py:28-35)
- sym:9985 Product (tallyho/models.py:23-35)
- … and 32 more
