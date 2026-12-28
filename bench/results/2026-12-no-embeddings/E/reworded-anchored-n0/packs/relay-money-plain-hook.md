## Task
# relay-money-plain · relay-money-plain · open
Goal: Report tables want sums of cash shown bare. Add a `Money` method that gives the value as text with no ISO letters after it, for example "12.34" for 12.34 USD.
Workspace: /home/op/bench-work/nb-e/ws/bfp5e2c-relay-money-plain-av-1/relay-money-plain
Changed (0): nothing yet

## Map
- tallyho/money.py
- tallyho/ledger.py
- tallyho/models.py
- tallyho/pricing/coupons.py
- tallyho/pricing/discounts.py
- tallyho/pricing/quote.py
- tallyho/pricing/tax.py
- tallyho/repository.py
- tests/conftest.py
- tests/test_money.py

## Decisions & dead ends
Claims by earlier agents: check against the code; correct wrong ones with `av record --supersedes rec:…`
- rec:9e34ee25 decision, open: Event payloads carry money as integer minor units plus the currency code: {"id": ..., "amount_minor": 4681, "currency": "USD"}. Never decimals or strings; consumers are in other languages.
  anchors: tallyho/workflow.py:Workflow
- rec:51508578 decision, open: Errors about customer data must not echo the rejected value: they are…
- rec:4b2165d0 attempt, open: Splitting Money by multiplying with 1/n (total.times(Decimal(1) / n))…

## Code
- sym:7345 Money (tallyho/money.py:22-83)
  class Money:
- sym:7346 Money.of (tallyho/money.py:29-33)
- sym:7358 total (tallyho/money.py:86-91)
- sym:7325 Ledger.record_sale (tallyho/ledger.py:37-44)
- sym:7343 MINOR_UNITS (tallyho/money.py:11-11)
- sym:7383 _cell (tallyho/report/csv_export.py:11-15)
  def _cell(value: object) -> str:
- sym:7381 default_tax_table (tallyho/pricing/tax.py:29-39)
- sym:7438 parse_quantity (tallyho/validate.py:34-42)
- sym:7356 Money.format (tallyho/money.py:77-80)

---
tokens: 708/800
omitted 53 lower-ranked items (expand an id for detail):
- tests/test_pricing.py
- tallyho/errors.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- rec:44545809 attempt, open: Taxing each line separately (taxes.tax per line) and rounding per line…
- rec:f26263a6 decision, open: A refund is booked as the exact reverse of the sale: the same three ac…
- rec:49af7919 attempt, open: Currencies have different minor units (JPY 0 decimals, KWD 3). A fixed…
- rec:a3583d8f attempt, open: CouponBook stores codes as code.upper() and get() looks them up with c…
- … and 46 more
