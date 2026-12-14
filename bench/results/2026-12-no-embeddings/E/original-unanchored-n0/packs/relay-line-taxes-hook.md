## Task
# relay-line-taxes · relay-line-taxes · open
Goal: Receipts must show the tax of each order line. Add `line_taxes` to Quote: a list of (sku, tax) pairs, one per taxable order line in order (lines exempt from tax are left out), filled in by quote_order.
Workspace: /home/op/bench-work/nb-e/ws/bfp5586-relay-line-taxes-av-1/relay-line-taxes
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
- rec:9790657b attempt, open: Taxing each line separately (taxes.tax per line) and rounding per line drifts from Quote.tax by a cent or more. Compute the tax once, then split it across lines by largest remainder.
- rec:4990c3e5 decision, open: A refund is booked as the exact reverse of the sale: the same three ac…
- rec:6b968c3e decision, open: Event payloads carry money as integer minor units plus the currency co…

## Code
- sym:3891 quote_order (tallyho/pricing/quote.py:30-53)
- sym:3889 Quote (tallyho/pricing/quote.py:16-27)
  class Quote:
- sym:3850 Order (tallyho/models.py:64-109)
  class Order:
- sym:3890 Quote.lines (tallyho/pricing/quote.py:23-27)
  def lines(self) -> list[str]:
- sym:3899 orders_to_csv (tallyho/report/csv_export.py:26-32)
- sym:3856 Order.to_dict (tallyho/models.py:98-109)
  def to_dict(self) -> dict:
- sym:3853 Order.remove (tallyho/models.py:86-89)
- sym:3852 Order.add (tallyho/models.py:76-84)
- sym:3896 ORDER_COLUMNS (tallyho/report/csv_export.py:8-8)

---
tokens: 700/800
omitted 48 lower-ranked items (expand an id for detail):
- tests/conftest.py
- tests/test_pricing.py
- tallyho/cli.py
- tallyho/config.py
- tallyho/ledger.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- rec:c000be93 attempt, open: Splitting Money by multiplying with 1/n (total.times(Decimal(1) / n))…
- rec:5b159315 attempt, open: CouponBook stores codes as code.upper() and get() looks them up with c…
- rec:cb5f3d17 attempt, open: list_page never returns more than max_page_size (100) records, whateve…
- … and 39 more
