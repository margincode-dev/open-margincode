## Task
# relay-takings-csv · relay-takings-csv · open
Goal: The accountant imports the shop's takings as CSV. Add `takings_to_csv(ledger)` to `tallyho.report.csv_export`: a header line `sales,tax,cash` and one row with the sales booked to revenue, the tax owed (tax_payable) and the cash taken, as plain amounts (`Money.amount`), each a positive number once orders are paid.

## Map
- tallyho/ledger.py
- tallyho/money.py
- tallyho/models.py
- tallyho/pricing/quote.py
- tallyho/pricing/tax.py
- tallyho/report/csv_export.py
- tallyho/workflow.py
- tallyho/cli.py
- tallyho/config.py
- tallyho/errors.py
- tallyho/events.py
- tallyho/pricing/coupons.py
- tallyho/pricing/discounts.py

## Decisions & dead ends
Claims by earlier agents: check against the code; correct wrong ones with `av record --supersedes rec:…`
- rec:a0e8ad76 attempt, open: Taxing each line separately (taxes.tax per line) and rounding per line drifts from Quote.tax by a cent or more. Compute the tax once, then split it across lines by largest remainder.
  anchors: tallyho/pricing/quote.py:quote_order
- rec:ed8d0972 decision, open: Ledger.balances() is debit minus credit for every account: after sales… (changed since recorded)

## Code
- sym:2606 Ledger (tallyho/ledger.py:26-60)
- sym:2669 orders_to_csv (tallyho/report/csv_export.py:26-32)
- sym:2637 Money.amount (tallyho/money.py:71-72)
- sym:2668 rows_to_csv (tallyho/report/csv_export.py:18-23)
- sym:2666 ORDER_COLUMNS (tallyho/report/csv_export.py:8-8)
- sym:2609 Ledger.record_sale (tallyho/ledger.py:41-48)
- sym:2667 _cell (tallyho/report/csv_export.py:11-15)
- sym:2670 render_table (tallyho/report/table.py:8-19)
- sym:2620 Order.currency (tallyho/models.py:73-74)
- sym:2627 _exponent (tallyho/money.py:14-18)

---
tokens: 704/800
omitted 41 lower-ranked items (expand an id for detail):
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- rec:4bf8556a attempt, open: Currencies have different minor units (JPY 0 decimals, KWD 3). A fixed…
- rec:6ba97141 attempt, open: CouponBook stores codes as code.upper() and get() looks them up with c…
- rec:48ee23cd attempt, open: Splitting Money by multiplying with 1/n (total.times(Decimal(1) / n))…
- rec:dd33585f decision, open: A refund is booked as the exact reverse of the sale: the same three ac…
- … and 36 more
