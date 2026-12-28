## Task
# relay-coupon-remove · relay-coupon-remove · open
Goal: Shops need to withdraw discount vouchers. Give the voucher register a `remove(...)` method: afterwards looking that voucher up finds nothing, and withdrawing one it never held is a no-op.
Workspace: /home/op/bench-work/nb-k/ws/bfp448b-relay-coupon-remove-av-1/relay-coupon-remove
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
- sym:10079 MemoryStore.delete (tallyho/store/memory.py:34-37)
  def delete(self, collection: str, record_id: str) -> None:
- sym:10016 Coupon.discount (tallyho/pricing/coupons.py:23-28)
  def discount(self, currency: str = "USD") -> Discount:
- sym:10030 apply_discounts (tallyho/pricing/discounts.py:46-67)
- sym:10062 RecordStore.delete (tallyho/store/base.py:32-33)
- sym:10028 FixedDiscount (tallyho/pricing/discounts.py:39-43)
- sym:10023 Discount (tallyho/pricing/discounts.py:17-23)
- sym:9968 ValidationError (tallyho/errors.py:8-17)
- sym:9984 OrderStatus (tallyho/models.py:14-19)
- sym:10032 Quote.lines (tallyho/pricing/quote.py:23-27)
- sym:10050 Repository.product (tallyho/repository.py:41-42)
- sym:9967 TallyError (tallyho/errors.py:4-5)
- sym:9980 Ledger.post (tallyho/ledger.py:28-35)
- sym:9985 Product (tallyho/models.py:23-35)
- sym:9993 Order.currency (tallyho/models.py:73-74)

---
tokens: 705/800
omitted 35 lower-ranked items (expand an id for detail):
- tallyho/store/base.py
- tallyho/store/jsonfile.py
- tallyho/validate.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- sym:9986 Product.__post_init__ (tallyho/models.py:30-35)
- sym:9991 OrderLine.subtotal (tallyho/models.py:59-60)
- sym:9994 Order.add (tallyho/models.py:76-84)
- sym:9996 Order.subtotal (tallyho/models.py:92-93)
- sym:9997 Order.item_count (tallyho/models.py:95-96)
- sym:9998 Order.to_dict (tallyho/models.py:98-109)
- … and 25 more
