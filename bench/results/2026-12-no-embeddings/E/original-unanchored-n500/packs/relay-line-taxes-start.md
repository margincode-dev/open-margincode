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
- rec:33a6e4d0 note, open: The repr of objects around `Quote` shows up in logs, so keep it short and free of large nested data.
  anchors: tallyho/pricing/quote.py:Quote
- rec:bf2866e6 note, open: The repr of objects around the `quote` module shows up in logs, so keep it short and free of large nested data.
  anchors: tallyho/pricing/quote.py

## Code
- sym:5551 quote_order (tallyho/pricing/quote.py:30-53)
- sym:5510 Order (tallyho/models.py:64-109)
  class Order:
- sym:5550 Quote.lines (tallyho/pricing/quote.py:23-27)
  def lines(self) -> list[str]:
- sym:5549 Quote (tallyho/pricing/quote.py:16-27)
  class Quote:
- sym:5513 Order.remove (tallyho/models.py:86-89)
- sym:5512 Order.add (tallyho/models.py:76-84)
- sym:5565 Repository (tallyho/repository.py:32-74)
  class Repository:
- sym:5509 OrderLine.subtotal (tallyho/models.py:59-60)
- sym:5511 Order.currency (tallyho/models.py:73-74)
- sym:5514 Order.subtotal (tallyho/models.py:92-93)

---
tokens: 724/800
omitted 166 lower-ranked items (expand an id for detail):
- tests/conftest.py
- tests/test_pricing.py
- tallyho/cli.py
- tallyho/config.py
- tallyho/ledger.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- rec:6dfa62ab attempt, open: Caching what `quote_order` returns in a module-level dict broke tests…
- rec:c916e89c decision, open: New optional parameters of `quote_order` are keyword-only (after *), s…
- rec:779eda80 decision, open: `quote_order` keeps its docstring as the one place its behaviour is de…
- rec:5b80aab0 decision, open: Type hints on `quote_order` use the built-in generics (list[str], dict…
- … and 156 more
