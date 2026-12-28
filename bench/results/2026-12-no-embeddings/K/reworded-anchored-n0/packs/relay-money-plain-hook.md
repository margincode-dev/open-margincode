## Task
# relay-money-plain · relay-money-plain · open
Goal: Report tables want sums of cash shown bare. Add a `Money` method that gives the value as text with no ISO letters after it, for example "12.34" for 12.34 USD.
Workspace: /home/op/bench-work/nb-k/ws/bfp3c4a-relay-money-plain-av-1/relay-money-plain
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

## Decisions & dead ends
Claims by earlier agents: check against the code; correct wrong ones with `av record --supersedes rec:…`
- rec:ee5be4af decision, open: A refund is booked as the exact reverse of the sale: the same three accounts with debit and credit swapped, memo "refund <order_id>", so reports pair a sale and its refund by id.
  anchors: tallyho/ledger.py:Ledger.record_sale
- rec:af850392 attempt, open: Splitting Money by multiplying with 1/n (total.times(Decimal(1) / n))…

## Code
- sym:7325 Ledger.record_sale (tallyho/ledger.py:37-44)
- sym:7345 Money (tallyho/money.py:22-83)
  class Money:
- sym:7383 _cell (tallyho/report/csv_export.py:11-15)
- sym:7438 parse_quantity (tallyho/validate.py:34-42)
- sym:7429 summarize (tallyho/text.py:33-56)
- sym:7384 rows_to_csv (tallyho/report/csv_export.py:18-23)
- sym:7385 orders_to_csv (tallyho/report/csv_export.py:26-32)
- sym:7324 Ledger.post (tallyho/ledger.py:28-35)
- sym:7326 Ledger.balances (tallyho/ledger.py:46-50)
- sym:7335 OrderLine.subtotal (tallyho/models.py:59-60)
- sym:7358 total (tallyho/money.py:86-91)

---
tokens: 720/800
omitted 42 lower-ranked items (expand an id for detail):
- tests/test_pricing.py
- tallyho/errors.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- rec:8cb85443 attempt, open: Taxing each line separately (taxes.tax per line) and rounding per line…
- rec:f3914787 attempt, open: Currencies have different minor units (JPY 0 decimals, KWD 3). A fixed…
- rec:661badba decision, open: Product slugs are the slugified SKU and name together: MUG-1 "Blue mug…
- sym:7340 Order.subtotal (tallyho/models.py:92-93)
- sym:7346 Money.of (tallyho/money.py:29-33)
- … and 34 more
