## Task
# relay-line-taxes · relay-line-taxes · open
Goal: Receipts must show the tax of each order line. Add `line_taxes` to Quote: a list of (sku, tax) pairs, one per taxable order line in order (lines exempt from tax are left out), filled in by quote_order.
Workspace: /home/op/bench-work/nb-e/ws/bfp50fc-relay-line-taxes-av-1/relay-line-taxes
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
- rec:16a7677c attempt, open: Taxing each line separately (taxes.tax per line) and rounding per line drifts from Quote.tax by a cent or more. Compute the tax once, then split it across lines by largest remainder.
  anchors: tallyho/pricing/quote.py:quote_order
- rec:9138e5db note, open: The repr of objects around `Quote` shows up in logs, so keep it short…
- rec:76658071 attempt, open: Adding type: ignore comments around `Workflow.pay` to quiet the checke…

## Code
- sym:2231 quote_order (tallyho/pricing/quote.py:30-53)
- sym:2229 Quote (tallyho/pricing/quote.py:16-27)
  class Quote:
- sym:2190 Order (tallyho/models.py:64-109)
  class Order:
- sym:2230 Quote.lines (tallyho/pricing/quote.py:23-27)
- sym:2239 orders_to_csv (tallyho/report/csv_export.py:26-32)
- sym:2196 Order.to_dict (tallyho/models.py:98-109)
- sym:2193 Order.remove (tallyho/models.py:86-89)
- sym:2192 Order.add (tallyho/models.py:76-84)
- sym:2236 ORDER_COLUMNS (tallyho/report/csv_export.py:8-8)

---
tokens: 721/800
omitted 172 lower-ranked items (expand an id for detail):
- tests/conftest.py
- tests/test_pricing.py
- tallyho/cli.py
- tallyho/config.py
- tallyho/ledger.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- rec:228e3e2e attempt, open: Caching what `quote_order` returns in a module-level dict broke tests…
- rec:fc46f3fd decision, open: New optional parameters of `quote_order` are keyword-only (after *), s…
- rec:97595b84 decision, open: `quote_order` keeps its docstring as the one place its behaviour is de…
- rec:af667adf decision, open: Type hints on `quote_order` use the built-in generics (list[str], dict…
- … and 162 more
