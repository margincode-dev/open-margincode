## Task
# relay-line-taxes · relay-line-taxes · open
Goal: Receipts must show the levy on every item row. Give the priced basket a list attribute of (sku, levy) pairs, one for each levied row in sequence (exempt rows are left out), filled in where the price breakdown is computed.
Workspace: /home/op/bench-work/nb-e/ws/bfp6277-relay-line-taxes-av-1/relay-line-taxes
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
- rec:1dcf05cb attempt, open: Caching what `check_sku` returns in a module-level dict broke tests that expect a fresh value per case.
  anchors: tallyho/validate.py:check_sku
- rec:df44043a attempt, open: Tried calling `check_sku` twice to force a refresh; the second call returned the same stale object and nothing updated.
  anchors: tallyho/validate.py:check_sku
- rec:ad34c416 attempt, open: Taxing each line separately (taxes.tax per line) and rounding per line…

## Code
- sym:8830 Order (tallyho/models.py:64-109)
  class Order:
- sym:8869 Quote (tallyho/pricing/quote.py:16-27)
  class Quote:
- sym:8880 render_table (tallyho/report/table.py:8-19)
  def render_table(headers: list[str], rows: list[list[str]], align: list[str] | None = None) -> str:
- sym:8800 cmd_products (tallyho/cli.py:20-23)
- sym:8875 default_tax_table (tallyho/pricing/tax.py:29-39)
- sym:8878 rows_to_csv (tallyho/report/csv_export.py:18-23)
- sym:8876 ORDER_COLUMNS (tallyho/report/csv_export.py:8-8)
- sym:8879 orders_to_csv (tallyho/report/csv_export.py:26-32)
- sym:8871 quote_order (tallyho/pricing/quote.py:30-53)

---
tokens: 698/800
omitted 39 lower-ranked items (expand an id for detail):
- rec:72fb07d8 attempt, open: Tried calling `TaxTable.tax` twice to force a refresh; the second call…
- rec:94618a7a attempt, open: Wrapping `TaxTable` in a bare try/except with a retry loop hid the rea…
- rec:d00c539f attempt, open: Moving the imports inside `OrderLine.subtotal` to speed up start-up sa…
- rec:e5bc8998 attempt, open: Tried calling `apply_discounts` twice to force a refresh; the second c…
- rec:ff4f3262 attempt, open: Wrapping `Discount` in a bare try/except with a retry loop hid the rea…
- … and 34 more
