## Task
# relay-money-plain · relay-money-plain · open
Goal: Report tables want amounts without the currency code. Add `Money.format_plain()`, returning the amount as text without the currency code, for example "12.34" for 12.34 USD.
Workspace: /home/op/bench-work/nb-e/ws/bfp4ccd-relay-money-plain-av-1/relay-money-plain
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
- sym:669 Config (tallyho/config.py:15-20)
  class Config:
- sym:716 Money.format (tallyho/money.py:77-80)
  def format(self) -> str:
- sym:686 Ledger.balances (tallyho/ledger.py:46-50)
  def balances(self) -> dict[str, Money]:
- sym:718 total (tallyho/money.py:86-91)
  def total(amounts, currency: str = "USD") -> Money:
- sym:682 Entry (tallyho/ledger.py:15-20)
  class Entry:
- sym:705 Money (tallyho/money.py:22-83)
  class Money:
- sym:667 cmd_export (tallyho/cli.py:26-28)
  def cmd_export(repo: Repository, args: argparse.Namespace) -> int:
- sym:706 Money.of (tallyho/money.py:29-33)
  def of(cls, amount: str | int | Decimal, currency: str = "USD") -> Money:
- sym:696 Order (tallyho/models.py:64-109)
  class Order:
- sym:685 Ledger.record_sale (tallyho/ledger.py:37-44)
- sym:720 Coupon.discount (tallyho/pricing/coupons.py:23-28)
- sym:666 cmd_products (tallyho/cli.py:20-23)
- sym:719 Coupon (tallyho/pricing/coupons.py:15-37)
  class Coupon:
- sym:675 CurrencyMismatch (tallyho/errors.py:20-21)
- sym:734 apply_discounts (tallyho/pricing/discounts.py:46-67)
- sym:697 Order.currency (tallyho/models.py:73-74)
- sym:700 Order.subtotal (tallyho/models.py:92-93)
- sym:704 _exponent (tallyho/money.py:14-18)
- sym:707 Money.zero (tallyho/money.py:36-37)
- sym:814 test_of_and_format (tests/test_money.py:9-12)

---
tokens: 679/800
