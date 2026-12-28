## Task
# relay-money-plain · relay-money-plain · open
Goal: Report tables want amounts without the currency code. Add `Money.format_plain()`, returning the amount as text without the currency code, for example "12.34" for 12.34 USD.
Workspace: /home/op/bench-work/nb-e/ws/bfp59a9-relay-money-plain-av-1/relay-money-plain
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
- sym:5696 Money.format (tallyho/money.py:77-80)
  def format(self) -> str:
- sym:5686 Money.of (tallyho/money.py:29-33)
  def of(cls, amount: str | int | Decimal, currency: str = "USD") -> Money:
- sym:5698 total (tallyho/money.py:86-91)
  def total(amounts, currency: str = "USD") -> Money:
- sym:5685 Money (tallyho/money.py:22-83)
  class Money:
- sym:5721 default_tax_table (tallyho/pricing/tax.py:29-39)
  def default_tax_table() -> TaxTable:
- sym:5683 MINOR_UNITS (tallyho/money.py:11-11)
  MINOR_UNITS = {"USD": 2, "EUR": 2, "GBP": 2, "JPY": 0, "KWD": 3}
- sym:5700 Coupon.discount (tallyho/pricing/coupons.py:23-28)
  def discount(self, currency: str = "USD") -> Discount:
- sym:5699 Coupon (tallyho/pricing/coupons.py:15-37)
  class Coupon:
- sym:5718 TaxTable (tallyho/pricing/tax.py:12-26)
  class TaxTable:
- sym:5697 Money.__str__ (tallyho/money.py:82-83)
  def __str__(self) -> str:
- sym:5714 apply_discounts (tallyho/pricing/discounts.py:46-67)
- sym:5677 Order.currency (tallyho/models.py:73-74)
  def currency(self) -> str:
- sym:5684 _exponent (tallyho/money.py:14-18)
- sym:5694 Money.amount (tallyho/money.py:71-72)
- sym:5794 test_of_and_format (tests/test_money.py:9-12)
- sym:5787 mug (tests/conftest.py:7-8)

---
tokens: 681/800
