## Task
# relay-line-taxes · relay-line-taxes · open
Goal: Receipts must show the levy on every item row. Give the priced basket a list attribute of (sku, levy) pairs, one for each levied row in sequence (exempt rows are left out), filled in where the price breakdown is computed.
Workspace: /home/op/bench-work/nb-e/ws/bfp5e2c-relay-line-taxes-av-1/relay-line-taxes
Changed (0): nothing yet

## Map
- repo map (35 files):
  .gitignore
  README.md
  pyproject.toml
  tallyho/ (25 files)
  tests/ (7 files)

## Decisions & dead ends
Claims by earlier agents: check against the code; correct wrong ones with `av record --supersedes rec:…`
- rec:76033892 decision, open: Order ids are "o" plus a six-digit zero-padded sequence (o000001, o000002, ...): the store lists records in id order, so padded sequence ids keep listings chronological. No UUIDs.
  anchors: tallyho/repository.py:Repository
- rec:bb57105e decision, open: A refund is booked as the exact reverse of the sale: the same three ac…
- rec:30a51b50 attempt, open: Taxing each line separately (taxes.tax per line) and rounding per line…
- rec:3194f463 intent, open: Earlier work on this code

## Code
- sym:7170 Order (tallyho/models.py:64-109)
  class Order:
- sym:7209 Quote (tallyho/pricing/quote.py:16-27)
  class Quote:
- sym:7220 render_table (tallyho/report/table.py:8-19)
- sym:7140 cmd_products (tallyho/cli.py:20-23)
- sym:7215 default_tax_table (tallyho/pricing/tax.py:29-39)
  def default_tax_table() -> TaxTable:
- sym:7218 rows_to_csv (tallyho/report/csv_export.py:18-23)
- sym:7216 ORDER_COLUMNS (tallyho/report/csv_export.py:8-8)
- sym:7219 orders_to_csv (tallyho/report/csv_export.py:26-32)
- sym:7211 quote_order (tallyho/pricing/quote.py:30-53)

---
tokens: 704/800
omitted 17 lower-ranked items (expand an id for detail):
- rec:8118a8c2 attempt, open: Splitting Money by multiplying with 1/n (total.times(Decimal(1) / n))…
- rec:1a08a1b6 attempt, open: CouponBook stores codes as code.upper() and get() looks them up with c…
- rec:e1f306d8 attempt, open: Currencies have different minor units (JPY 0 decimals, KWD 3). A fixed…
- rec:4e5b1d1a attempt, open: list_page never returns more than max_page_size (100) records, whateve…
- rec:713e04bc decision, open: Event payloads carry money as integer minor units plus the currency co…
- … and 12 more
