## Task
# relay-quote-split · relay-quote-split · open
Goal: Shoppers want to share a bill evenly between several payers. Give `Quote` a method that takes the number of payers and says what every payer owes, as a list of amounts in the bill's currency; refuse a payer count below 1 with the package's usual exception.
Workspace: /home/op/bench-work/nb-e/ws/bfp66f5-relay-quote-split-av-1/relay-quote-split
Changed (0): nothing yet

## Map
- tallyho/pricing/quote.py
- tallyho/ledger.py
- tallyho/models.py
- tallyho/money.py
- tallyho/pricing/coupons.py
- tallyho/pricing/discounts.py
- tallyho/pricing/tax.py
- tallyho/report/csv_export.py
- tallyho/repository.py
- tallyho/workflow.py

## Code
- sym:11143 Ledger.record_sale (tallyho/ledger.py:37-44)
  def record_sale(self, on: date, order_id: str, quote: Quote) -> None:
- sym:11193 Quote (tallyho/pricing/quote.py:16-27)
  class Quote:
- sym:11195 quote_order (tallyho/pricing/quote.py:30-53)
- sym:11154 Order (tallyho/models.py:64-109)
  class Order:
- sym:11153 OrderLine.subtotal (tallyho/models.py:59-60)
  def subtotal(self) -> Money:
- sym:11129 TallyError (tallyho/errors.py:4-5)
- sym:11151 OrderLine (tallyho/models.py:51-60)
  class OrderLine:
- sym:11144 Ledger.balances (tallyho/ledger.py:46-50)
- sym:11188 PercentDiscount.__post_init__ (tallyho/pricing/discounts.py:30-32)
- sym:11141 Ledger (tallyho/ledger.py:24-53)
- sym:11124 cmd_products (tallyho/cli.py:20-23)
- sym:11187 PercentDiscount (tallyho/pricing/discounts.py:27-35)
- sym:11243 iter_records (tallyho/store/scan.py:10-20)
- sym:11140 Entry (tallyho/ledger.py:15-20)

---
tokens: 712/800
omitted 24 lower-ranked items (expand an id for detail):
- tests/conftest.py
- tests/test_pricing.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- sym:11142 Ledger.post (tallyho/ledger.py:28-35)
- sym:11155 Order.currency (tallyho/models.py:73-74)
- sym:11158 Order.subtotal (tallyho/models.py:92-93)
- sym:11163 Money (tallyho/money.py:22-83)
- sym:11165 Money.zero (tallyho/money.py:36-37)
- sym:11176 total (tallyho/money.py:86-91)
- sym:11180 CouponBook (tallyho/pricing/coupons.py:40-63)
- … and 14 more
