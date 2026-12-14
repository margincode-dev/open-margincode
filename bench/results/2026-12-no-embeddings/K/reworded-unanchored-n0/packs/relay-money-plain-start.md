## Task
# relay-money-plain · relay-money-plain · open
Goal: Report tables want sums of cash shown bare. Add a `Money` method that gives the value as text with no ISO letters after it, for example "12.34" for 12.34 USD.
Workspace: /home/op/bench-work/nb-k/ws/bfp448b-relay-money-plain-av-1/relay-money-plain
Changed (0): nothing yet

## Map
- tallyho/money.py
- tallyho/ledger.py
- tallyho/models.py
- tallyho/pricing/coupons.py
- tallyho/pricing/discounts.py
- tallyho/pricing/quote.py
- tallyho/pricing/tax.py
- tallyho/repository.py
- tests/conftest.py
- tests/test_money.py
- tests/test_pricing.py

## Code
- sym:10645 Ledger.record_sale (tallyho/ledger.py:37-44)
  def record_sale(self, on: date, order_id: str, quote: Quote) -> None:
- sym:10665 Money (tallyho/money.py:22-83)
  class Money:
- sym:10703 _cell (tallyho/report/csv_export.py:11-15)
  def _cell(value: object) -> str:
- sym:10758 parse_quantity (tallyho/validate.py:34-42)
  def parse_quantity(text: str) -> int:
- sym:10749 summarize (tallyho/text.py:33-56)
- sym:10704 rows_to_csv (tallyho/report/csv_export.py:18-23)
- sym:10705 orders_to_csv (tallyho/report/csv_export.py:26-32)
- sym:10644 Ledger.post (tallyho/ledger.py:28-35)
- sym:10646 Ledger.balances (tallyho/ledger.py:46-50)
- sym:10655 OrderLine.subtotal (tallyho/models.py:59-60)
  def subtotal(self) -> Money:
- sym:10660 Order.subtotal (tallyho/models.py:92-93)
- sym:10666 Money.of (tallyho/money.py:29-33)
- sym:10667 Money.zero (tallyho/money.py:36-37)
- sym:10668 Money._check (tallyho/money.py:39-43)

---
tokens: 714/800
omitted 35 lower-ranked items (expand an id for detail):
- tallyho/errors.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- sym:10669 Money.__add__ (tallyho/money.py:45-47)
- sym:10670 Money.__sub__ (tallyho/money.py:49-51)
- sym:10671 Money.__neg__ (tallyho/money.py:53-54)
- sym:10672 Money.times (tallyho/money.py:56-61)
- sym:10673 Money.allocate (tallyho/money.py:63-68)
- sym:10678 total (tallyho/money.py:86-91)
- sym:10680 Coupon.discount (tallyho/pricing/coupons.py:23-28)
- … and 26 more
