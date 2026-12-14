## Task
# relay-coupon-remove · relay-coupon-remove · open
Goal: Shops need to withdraw coupons. Add `CouponBook.remove(code)`: afterwards `get` no longer finds that coupon, and removing a code the book does not know does nothing.
Workspace: /home/op/bench-work/nb-e/ws/bfp5586-relay-coupon-remove-av-1/relay-coupon-remove
Changed (0): nothing yet

## Map
- repo map (35 files):
  .gitignore
  README.md
  pyproject.toml
  tallyho/ (25 files)
  tests/ (7 files)

## Code
- sym:3352 Order (tallyho/models.py:64-109)
  class Order:
- sym:3378 CouponBook (tallyho/pricing/coupons.py:40-63)
  class CouponBook:
- sym:3338 Entry (tallyho/ledger.py:15-20)
  class Entry:
- sym:3380 CouponBook.add (tallyho/pricing/coupons.py:46-47)
  def add(self, coupon: Coupon) -> None:
- sym:3341 Ledger.record_sale (tallyho/ledger.py:37-44)
- sym:3381 CouponBook.get (tallyho/pricing/coupons.py:49-50)
  def get(self, code: str) -> Coupon | None:
- sym:3344 OrderStatus (tallyho/models.py:14-19)
- sym:3379 CouponBook.__init__ (tallyho/pricing/coupons.py:43-44)
- sym:3349 OrderLine (tallyho/models.py:51-60)
  class OrderLine:
- sym:3457 Workflow.__init__ (tallyho/workflow.py:24-27)
- sym:3334 EventBus (tallyho/events.py:11-22)
- sym:3382 CouponBook.discounts_for (tallyho/pricing/coupons.py:52-63)
- sym:3325 Config (tallyho/config.py:15-20)
- sym:3393 quote_order (tallyho/pricing/quote.py:30-53)
- sym:3348 Customer.__post_init__ (tallyho/models.py:46-47)
- sym:3326 load_config (tallyho/config.py:23-47)

---
tokens: 608/800
omitted 4 lower-ranked items (expand an id for detail):
- sym:3337 EventBus.publish (tallyho/events.py:19-22)
- sym:3375 Coupon (tallyho/pricing/coupons.py:15-37)
- sym:3395 TaxTable.rate (tallyho/pricing/tax.py:19-23)
- sym:3477 test_coupon_book_skips_unknown (tests/test_pricing.py:27-31)
