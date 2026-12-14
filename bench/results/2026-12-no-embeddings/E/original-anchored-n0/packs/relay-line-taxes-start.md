## Task
# relay-line-taxes · relay-line-taxes · open
Goal: Receipts must show the tax of each order line. Add `line_taxes` to Quote: a list of (sku, tax) pairs, one per taxable order line in order (lines exempt from tax are left out), filled in by quote_order.
Workspace: /home/op/bench-work/nb-e/ws/bfp4ccd-relay-line-taxes-av-1/relay-line-taxes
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
- rec:23daed35 attempt, open: Taxing each line separately (taxes.tax per line) and rounding per line drifts from Quote.tax by a cent or more. Compute the tax once, then split it across lines by largest remainder.
  anchors: tallyho/pricing/quote.py:quote_order
- rec:9f41c830 decision, open: A refund is booked as the exact reverse of the sale: the same three ac…
- rec:abb07b53 attempt, open: CouponBook stores codes as code.upper() and get() looks them up with c…

## Code
- sym:571 quote_order (tallyho/pricing/quote.py:30-53)
- sym:530 Order (tallyho/models.py:64-109)
  class Order:
- sym:570 Quote.lines (tallyho/pricing/quote.py:23-27)
- sym:569 Quote (tallyho/pricing/quote.py:16-27)
  class Quote:
- sym:533 Order.remove (tallyho/models.py:86-89)
- sym:532 Order.add (tallyho/models.py:76-84)
- sym:585 Repository (tallyho/repository.py:32-74)
- sym:529 OrderLine.subtotal (tallyho/models.py:59-60)
- sym:531 Order.currency (tallyho/models.py:73-74)
- sym:534 Order.subtotal (tallyho/models.py:92-93)

---
tokens: 720/800
omitted 39 lower-ranked items (expand an id for detail):
- tests/conftest.py
- tests/test_pricing.py
- tallyho/cli.py
- tallyho/config.py
- tallyho/ledger.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- rec:fa001dff decision, open: Product slugs are the slugified SKU and name together: MUG-1 "Blue mug…
- sym:539 Money (tallyho/money.py:22-83)
- sym:552 total (tallyho/money.py:86-91)
- sym:556 CouponBook (tallyho/pricing/coupons.py:40-63)
- sym:560 CouponBook.discounts_for (tallyho/pricing/coupons.py:52-63)
- … and 28 more
