## Task
# relay-line-taxes · relay-line-taxes · open
Goal: Receipts must show the tax of each order line. Add `line_taxes` to Quote: a list of (sku, tax) pairs, one per taxable order line in order (lines exempt from tax are left out), filled in by quote_order.
Workspace: /home/op/bench-work/nb-e/ws/bfp59a9-relay-line-taxes-av-1/relay-line-taxes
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

## Decisions & dead ends
Claims by earlier agents: check against the code; correct wrong ones with `av record --supersedes rec:…`
- rec:532f30ad attempt, open: Taxing each line separately (taxes.tax per line) and rounding per line drifts from Quote.tax by a cent or more. Compute the tax once, then split it across lines by largest remainder.
- rec:60613ab2 note, open: The repr of objects around `OrderLine` shows up in logs, so keep it short and free of large nested data.
  anchors: tallyho/models.py:OrderLine
- rec:303cd370 attempt, open: Replacing the loop in `default_tax_table` with a comprehension made it…

## Code
- sym:5551 quote_order (tallyho/pricing/quote.py:30-53)
- sym:5549 Quote (tallyho/pricing/quote.py:16-27)
  class Quote:
- sym:5510 Order (tallyho/models.py:64-109)
  class Order:
- sym:5550 Quote.lines (tallyho/pricing/quote.py:23-27)
- sym:5559 orders_to_csv (tallyho/report/csv_export.py:26-32)
- sym:5516 Order.to_dict (tallyho/models.py:98-109)
- sym:5513 Order.remove (tallyho/models.py:86-89)
- sym:5512 Order.add (tallyho/models.py:76-84)
- sym:5556 ORDER_COLUMNS (tallyho/report/csv_export.py:8-8)

---
tokens: 722/800
omitted 176 lower-ranked items (expand an id for detail):
- tests/conftest.py
- tests/test_pricing.py
- tallyho/cli.py
- tallyho/config.py
- tallyho/ledger.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- rec:6dfa62ab attempt, open: Caching what `quote_order` returns in a module-level dict broke tests…
- rec:c916e89c decision, open: New optional parameters of `quote_order` are keyword-only (after *), s…
- rec:f2ddbefe note, open: Remember `quote_order` is not thread-safe; each worker needs its own i…
- rec:0a148690 note, open: Benchmarks for `quote_order` are in a separate, manual job; the unit t…
- … and 166 more
