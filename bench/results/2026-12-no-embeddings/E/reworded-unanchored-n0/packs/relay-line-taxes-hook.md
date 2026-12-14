## Task
# relay-line-taxes · relay-line-taxes · open
Goal: Receipts must show the levy on every item row. Give the priced basket a list attribute of (sku, levy) pairs, one for each levied row in sequence (exempt rows are left out), filled in where the price breakdown is computed.
Workspace: /home/op/bench-work/nb-e/ws/bfp66f5-relay-line-taxes-av-1/relay-line-taxes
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
- rec:393bdc00 decision, open: Order ids are "o" plus a six-digit zero-padded sequence (o000001, o000002, ...): the store lists records in id order, so padded sequence ids keep listings chronological. No UUIDs.
- rec:3e089217 decision, open: A refund is booked as the exact reverse of the sale: the same three ac…
- rec:b7c5c4de attempt, open: Taxing each line separately (taxes.tax per line) and rounding per line…
- rec:c103ff54 intent, open: Earlier work on this code

## Code
- sym:10490 Order (tallyho/models.py:64-109)
  class Order:
- sym:10529 Quote (tallyho/pricing/quote.py:16-27)
  class Quote:
- sym:10540 render_table (tallyho/report/table.py:8-19)
- sym:10460 cmd_products (tallyho/cli.py:20-23)
  def cmd_products(repo: Repository, args: argparse.Namespace) -> int:
- sym:10535 default_tax_table (tallyho/pricing/tax.py:29-39)
- sym:10538 rows_to_csv (tallyho/report/csv_export.py:18-23)
- sym:10536 ORDER_COLUMNS (tallyho/report/csv_export.py:8-8)
- sym:10539 orders_to_csv (tallyho/report/csv_export.py:26-32)
- sym:10531 quote_order (tallyho/pricing/quote.py:30-53)

---
tokens: 691/800
omitted 17 lower-ranked items (expand an id for detail):
- rec:179f0038 attempt, open: Splitting Money by multiplying with 1/n (total.times(Decimal(1) / n))…
- rec:6d553abd attempt, open: CouponBook stores codes as code.upper() and get() looks them up with c…
- rec:d158bd1d attempt, open: Currencies have different minor units (JPY 0 decimals, KWD 3). A fixed…
- rec:178a68bb attempt, open: list_page never returns more than max_page_size (100) records, whateve…
- rec:6d107bc2 decision, open: Event payloads carry money as integer minor units plus the currency co…
- … and 12 more
