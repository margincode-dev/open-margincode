## Task
# relay-quote-split · relay-quote-split · open
Goal: Shoppers want to share a bill evenly between several payers. Give `Quote` a method that takes the number of payers and says what every payer owes, as a list of amounts in the bill's currency; refuse a payer count below 1 with the package's usual exception.
Workspace: /home/op/bench-work/nb-e/ws/bfp5e2c-relay-quote-split-av-1/relay-quote-split
Changed (0): nothing yet

## Map
- tallyho/pricing/quote.py
- tallyho/ledger.py
- tallyho/models.py
- tallyho/money.py
- tallyho/pricing/coupons.py
- tallyho/pricing/discounts.py
- tallyho/pricing/tax.py
- tallyho/report/csv_export.py
- tallyho/repository.py

## Decisions & dead ends
Claims by earlier agents: check against the code; correct wrong ones with `av record --supersedes rec:…`
- rec:9cc1cf84 attempt, open: Taxing each line separately (taxes.tax per line) and rounding per line drifts from Quote.tax by a cent or more. Compute the tax once, then split it across lines by largest remainder.
  anchors: tallyho/pricing/quote.py:quote_order
- rec:82fc6ab1 decision, open: A refund is booked as the exact reverse of the sale: the same three ac…

## Code
- sym:7873 Quote (tallyho/pricing/quote.py:16-27)
  class Quote:
- sym:7875 quote_order (tallyho/pricing/quote.py:30-53)
- sym:7823 Ledger.record_sale (tallyho/ledger.py:37-44)
- sym:7809 TallyError (tallyho/errors.py:4-5)
- sym:7868 PercentDiscount.__post_init__ (tallyho/pricing/discounts.py:30-32)
- sym:7867 PercentDiscount (tallyho/pricing/discounts.py:27-35)
- sym:7923 iter_records (tallyho/store/scan.py:10-20)
- sym:7822 Ledger.post (tallyho/ledger.py:28-35)
- sym:7833 OrderLine.subtotal (tallyho/models.py:59-60)
- sym:7834 Order (tallyho/models.py:64-109)
  class Order:

---
tokens: 721/800
omitted 25 lower-ranked items (expand an id for detail):
- tallyho/workflow.py
- tests/conftest.py
- tests/test_pricing.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- rec:80b0f82e attempt, open: CouponBook stores codes as code.upper() and get() looks them up with c…
- sym:7835 Order.currency (tallyho/models.py:73-74)
- sym:7838 Order.subtotal (tallyho/models.py:92-93)
- sym:7843 Money (tallyho/money.py:22-83)
- sym:7845 Money.zero (tallyho/money.py:36-37)
- sym:7856 total (tallyho/money.py:86-91)
- … and 15 more
