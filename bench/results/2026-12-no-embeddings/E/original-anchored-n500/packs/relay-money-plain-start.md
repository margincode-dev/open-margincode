## Task
# relay-money-plain · relay-money-plain · open
Goal: Report tables want amounts without the currency code. Add `Money.format_plain()`, returning the amount as text without the currency code, for example "12.34" for 12.34 USD.
Workspace: /home/op/bench-work/nb-e/ws/bfp50fc-relay-money-plain-av-1/relay-money-plain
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
- sym:2376 Money.format (tallyho/money.py:77-80)
  def format(self) -> str:
- sym:2378 total (tallyho/money.py:86-91)
  def total(amounts, currency: str = "USD") -> Money:
- sym:2365 Money (tallyho/money.py:22-83)
  class Money:
- sym:2366 Money.of (tallyho/money.py:29-33)
  def of(cls, amount: str | int | Decimal, currency: str = "USD") -> Money:
- sym:2380 Coupon.discount (tallyho/pricing/coupons.py:23-28)
  def discount(self, currency: str = "USD") -> Discount:
- sym:2379 Coupon (tallyho/pricing/coupons.py:15-37)
  class Coupon:
- sym:2394 apply_discounts (tallyho/pricing/discounts.py:46-67)
  def apply_discounts(subtotal: Money, discounts: list[Discount]) -> tuple[Money, list[tuple[str, Money]]]:
- sym:2345 Ledger.record_sale (tallyho/ledger.py:37-44)
  def record_sale(self, on: date, order_id: str, quote: Quote) -> None:
- sym:2357 Order.currency (tallyho/models.py:73-74)
  def currency(self) -> str:
- sym:2360 Order.subtotal (tallyho/models.py:92-93)
  def subtotal(self) -> Money:
- sym:2364 _exponent (tallyho/money.py:14-18)
  def _exponent(currency: str) -> int:
- sym:2474 test_of_and_format (tests/test_money.py:9-12)
  def test_of_and_format():

---
tokens: 615/800
