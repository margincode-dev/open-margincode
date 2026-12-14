## Task
# relay-money-plain · relay-money-plain · open
Goal: Report tables want sums of cash shown bare. Add a `Money` method that gives the value as text with no ISO letters after it, for example "12.34" for 12.34 USD.
Workspace: /home/op/bench-work/nb-e/ws/bfp66f5-relay-money-plain-av-1/relay-money-plain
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
- sym:10646 Ledger.balances (tallyho/ledger.py:46-50)
  def balances(self) -> dict[str, Money]:
- sym:10665 Money (tallyho/money.py:22-83)
  class Money:
- sym:10642 Entry (tallyho/ledger.py:15-20)
  class Entry:
- sym:10656 Order (tallyho/models.py:64-109)
  class Order:
- sym:10635 CurrencyMismatch (tallyho/errors.py:20-21)
- sym:10629 Config (tallyho/config.py:15-20)
- sym:10703 _cell (tallyho/report/csv_export.py:11-15)
- sym:10758 parse_quantity (tallyho/validate.py:34-42)
- sym:10749 summarize (tallyho/text.py:33-56)
- sym:10704 rows_to_csv (tallyho/report/csv_export.py:18-23)
- sym:10705 orders_to_csv (tallyho/report/csv_export.py:26-32)
- sym:10653 OrderLine (tallyho/models.py:51-60)
- sym:10643 Ledger (tallyho/ledger.py:24-53)
- sym:10644 Ledger.post (tallyho/ledger.py:28-35)

---
tokens: 711/800
omitted 37 lower-ranked items (expand an id for detail):
- tallyho/errors.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- sym:10655 OrderLine.subtotal (tallyho/models.py:59-60)
- sym:10660 Order.subtotal (tallyho/models.py:92-93)
- sym:10666 Money.of (tallyho/money.py:29-33)
- sym:10667 Money.zero (tallyho/money.py:36-37)
- sym:10668 Money._check (tallyho/money.py:39-43)
- sym:10669 Money.__add__ (tallyho/money.py:45-47)
- sym:10670 Money.__sub__ (tallyho/money.py:49-51)
- … and 28 more
