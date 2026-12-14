## Task
# relay-line-taxes · relay-line-taxes · open
Goal: Receipts must show the tax of each order line. Add `line_taxes` to Quote: a list of (sku, tax) pairs, one per taxable order line in order (lines exempt from tax are left out), filled in by quote_order.
Workspace: /home/op/bench-work/nb-e/ws/bfp5586-relay-line-taxes-av-1/relay-line-taxes
Changed (0): nothing yet

## Map
- tallyho/pricing/quote.py
- tallyho/models.py
- tallyho/money.py
- tallyho/pricing/coupons.py
- tallyho/pricing/discounts.py
- tallyho/pricing/tax.py
- tallyho/report/csv_export.py
- tallyho/repository.py
- tallyho/workflow.py
- tests/conftest.py

## Code
- sym:3850 Order (tallyho/models.py:64-109)
  class Order:
- sym:3891 quote_order (tallyho/pricing/quote.py:30-53)
  def quote_order( order: Order, coupons: CouponBook | None = None, taxes: TaxTable | None = None, today: date | None = None, ) -> Quote:
- sym:3890 Quote.lines (tallyho/pricing/quote.py:23-27)
- sym:3849 OrderLine.subtotal (tallyho/models.py:59-60)
- sym:3889 Quote (tallyho/pricing/quote.py:16-27)
- sym:3839 Ledger.record_sale (tallyho/ledger.py:37-44)
- sym:3821 cmd_export (tallyho/cli.py:26-28)
- sym:3853 Order.remove (tallyho/models.py:86-89)
- sym:3842 OrderStatus (tallyho/models.py:14-19)
- sym:3852 Order.add (tallyho/models.py:76-84)
- sym:3847 OrderLine (tallyho/models.py:51-60)
- sym:3823 Config (tallyho/config.py:15-20)
- sym:3848 OrderLine.__post_init__ (tallyho/models.py:55-56)
- sym:3905 Repository (tallyho/repository.py:32-74)
- sym:3843 Product (tallyho/models.py:23-35)

---
tokens: 714/800
omitted 35 lower-ranked items (expand an id for detail):
- tests/test_pricing.py
- tallyho/cli.py
- tallyho/config.py
- tallyho/ledger.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- sym:3851 Order.currency (tallyho/models.py:73-74)
- sym:3854 Order.subtotal (tallyho/models.py:92-93)
- sym:3859 Money (tallyho/money.py:22-83)
- sym:3872 total (tallyho/money.py:86-91)
- sym:3876 CouponBook (tallyho/pricing/coupons.py:40-63)
- sym:3880 CouponBook.discounts_for (tallyho/pricing/coupons.py:52-63)
- … and 24 more
