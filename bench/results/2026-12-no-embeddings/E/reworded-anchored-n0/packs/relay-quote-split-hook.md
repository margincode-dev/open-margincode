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
- rec:b6ae111d attempt, open: Currencies have different minor units (JPY 0 decimals, KWD 3). A fixed…
- rec:9cc1cf84 attempt, open: Taxing each line separately (taxes.tax per line) and rounding per line drifts from Quote.tax by a cent or more. Compute the tax once, then split it across lines by largest remainder.
  anchors: tallyho/pricing/quote.py:quote_order
- rec:0bff14ae decision, open: Event payloads carry money as integer minor units plus the currency co…

## Code
- sym:7873 Quote (tallyho/pricing/quote.py:16-27)
  class Quote:
- sym:7875 quote_order (tallyho/pricing/quote.py:30-53)
- sym:7823 Ledger.record_sale (tallyho/ledger.py:37-44)
- sym:7874 Quote.lines (tallyho/pricing/quote.py:23-27)
- sym:7843 Money (tallyho/money.py:22-83)
  class Money:
- sym:7834 Order (tallyho/models.py:64-109)
- sym:7809 TallyError (tallyho/errors.py:4-5)
- sym:7851 Money.allocate (tallyho/money.py:63-68)
- sym:7868 PercentDiscount.__post_init__ (tallyho/pricing/discounts.py:30-32)

---
tokens: 724/800
omitted 36 lower-ranked items (expand an id for detail):
- tallyho/workflow.py
- tests/conftest.py
- tests/test_pricing.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- rec:82fc6ab1 decision, open: A refund is booked as the exact reverse of the sale: the same three ac…
- rec:00a31056 attempt, open: Splitting Money by multiplying with 1/n (total.times(Decimal(1) / n))…
- rec:80b0f82e attempt, open: CouponBook stores codes as code.upper() and get() looks them up with c…
- rec:635308a6 attempt, open: list_page never returns more than max_page_size (100) records, whateve…
- … and 28 more
