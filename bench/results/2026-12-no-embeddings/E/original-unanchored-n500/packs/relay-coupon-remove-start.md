## Task
# relay-coupon-remove · relay-coupon-remove · open
Goal: Shops need to withdraw coupons. Add `CouponBook.remove(code)`: afterwards `get` no longer finds that coupon, and removing a code the book does not know does nothing.
Workspace: /home/op/bench-work/nb-e/ws/bfp59a9-relay-coupon-remove-av-1/relay-coupon-remove
Changed (0): nothing yet

## Map
- repo map (35 files):
  .gitignore
  README.md
  pyproject.toml
  tallyho/ (25 files)
    __init__.py
    cli.py
    config.py
    errors.py
    events.py
    ledger.py
    models.py
    money.py
    … +7 more
  tests/ (7 files)
    conftest.py
    test_models.py
    test_money.py
    test_pricing.py
    test_report.py
    test_store.py
    test_text.py

## Code
- sym:5038 CouponBook (tallyho/pricing/coupons.py:40-63)
  class CouponBook:
- sym:5041 CouponBook.get (tallyho/pricing/coupons.py:49-50)
  def get(self, code: str) -> Coupon | None:
- sym:5040 CouponBook.add (tallyho/pricing/coupons.py:46-47)
  def add(self, coupon: Coupon) -> None:
- sym:5039 CouponBook.__init__ (tallyho/pricing/coupons.py:43-44)
  def __init__(self, coupons: list[Coupon] | None = None) -> None:
- sym:5042 CouponBook.discounts_for (tallyho/pricing/coupons.py:52-63)
  def discounts_for(self, codes: list[str], subtotal: Money, tier: str, today: date) -> list[Discount]:
- sym:5035 Coupon (tallyho/pricing/coupons.py:15-37)
  class Coupon:
- sym:5117 Workflow.__init__ (tallyho/workflow.py:24-27)
  def __init__(self, ledger: Ledger, bus: EventBus | None = None, coupons: CouponBook | None = None) -> None:
- sym:5012 Order (tallyho/models.py:64-109)
  class Order:
- sym:5053 quote_order (tallyho/pricing/quote.py:30-53)
- sym:5067 Repository (tallyho/repository.py:32-74)
  class Repository:
- sym:4986 load_config (tallyho/config.py:23-47)
  def load_config(path: str | Path) -> Config:
- sym:4997 EventBus.publish (tallyho/events.py:19-22)
- sym:5055 TaxTable.rate (tallyho/pricing/tax.py:19-23)
- sym:5064 product_from_record (tallyho/repository.py:19-21)
- sym:5137 test_coupon_book_skips_unknown (tests/test_pricing.py:27-31)
  def test_coupon_book_skips_unknown(order):

---
tokens: 681/800
