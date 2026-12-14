## Task
# relay-line-taxes · relay-line-taxes · open
Goal: Receipts must show the levy on every item row. Give the priced basket a list attribute of (sku, levy) pairs, one for each levied row in sequence (exempt rows are left out), filled in where the price breakdown is computed.
Workspace: /home/op/bench-work/nb-e/ws/bfp6b19-relay-line-taxes-av-1/relay-line-taxes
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
- rec:5af1b280 attempt, open: Caching what `check_sku` returns in a module-level dict broke tests that expect a fresh value per case.
  anchors: tallyho/validate.py:check_sku
- rec:c9ee2adc attempt, open: Tried calling `check_sku` twice to force a refresh; the second call returned the same stale object and nothing updated.
  anchors: tallyho/validate.py:check_sku
- rec:914e2682 attempt, open: Taxing each line separately (taxes.tax per line) and rounding per line drifts from Quote.tax by a cent or more. Compute the tax once, then split it across lines by largest remainder.

## Code
- sym:12150 Order (tallyho/models.py:64-109)
  class Order:
- sym:12189 Quote (tallyho/pricing/quote.py:16-27)
  class Quote:
- sym:12200 render_table (tallyho/report/table.py:8-19)
- sym:12120 cmd_products (tallyho/cli.py:20-23)
- sym:12195 default_tax_table (tallyho/pricing/tax.py:29-39)
- sym:12198 rows_to_csv (tallyho/report/csv_export.py:18-23)
- sym:12196 ORDER_COLUMNS (tallyho/report/csv_export.py:8-8)
- sym:12199 orders_to_csv (tallyho/report/csv_export.py:26-32)
- sym:12191 quote_order (tallyho/pricing/quote.py:30-53)

---
tokens: 695/800
omitted 39 lower-ranked items (expand an id for detail):
- rec:bbd7644d attempt, open: Tried calling `TaxTable.tax` twice to force a refresh; the second call…
- rec:2c68b0d6 attempt, open: Wrapping `TaxTable` in a bare try/except with a retry loop hid the rea…
- rec:7eec74ff attempt, open: Moving the imports inside `OrderLine.subtotal` to speed up start-up sa…
- rec:eced94b0 attempt, open: Tried calling `apply_discounts` twice to force a refresh; the second c…
- rec:a419c724 attempt, open: Wrapping `Discount` in a bare try/except with a retry loop hid the rea…
- … and 34 more
