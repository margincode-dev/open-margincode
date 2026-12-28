## Task
# relay-ledger-refund · relay-ledger-refund · open
Goal: Accounting needs refunds booked. Add `Ledger.record_refund(on, order_id, quote)`, which books the refund of a paid order whose sale was booked with record_sale.
Workspace: /home/op/bench-work/nb-e/ws/bfp4ccd-relay-ledger-refund-av-1/relay-ledger-refund
Changed (0): nothing yet

## Map
- tallyho/ledger.py
- tallyho/pricing/quote.py
- tallyho/models.py
- tallyho/money.py
- tallyho/pricing/tax.py
- tallyho/workflow.py
- tallyho/config.py
- tallyho/errors.py
- tallyho/pricing/coupons.py
- tallyho/pricing/discounts.py

## Decisions & dead ends
Claims by earlier agents: check against the code; correct wrong ones with `av record --supersedes rec:…`
- rec:94b94d62 decision, open: A refund is booked as the exact reverse of the sale: the same three accounts with debit and credit swapped, memo "refund <order_id>", so reports pair a sale and its refund by id.
  anchors: tallyho/ledger.py:Ledger.record_sale
- rec:f4f11a22 attempt, open: Taxing each line separately (taxes.tax per line) and rounding per line…

## Code
- sym:353 Ledger.record_sale (tallyho/ledger.py:37-44)
- sym:472 Workflow.pay (tallyho/workflow.py:41-44)
- sym:405 quote_order (tallyho/pricing/quote.py:30-53)
- sym:403 Quote (tallyho/pricing/quote.py:16-27)
  class Quote:
- sym:356 OrderStatus (tallyho/models.py:14-19)
- sym:468 Workflow (tallyho/workflow.py:23-50)
  class Workflow:
- sym:351 Ledger (tallyho/ledger.py:24-53)
- sym:467 _ALLOWED (tallyho/workflow.py:14-20)
- sym:352 Ledger.post (tallyho/ledger.py:28-35)
- sym:365 Order.currency (tallyho/models.py:73-74)
- sym:373 Money (tallyho/money.py:22-83)
- sym:375 Money.zero (tallyho/money.py:36-37)

---
tokens: 709/800
omitted 40 lower-ranked items (expand an id for detail):
- tallyho/report/csv_export.py
- tallyho/repository.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- rec:85be9d4b attempt, open: Currencies have different minor units (JPY 0 decimals, KWD 3). A fixed…
- rec:6bc8f16f attempt, open: CouponBook stores codes as code.upper() and get() looks them up with c…
- rec:6a55eaf1 attempt, open: Splitting Money by multiplying with 1/n (total.times(Decimal(1) / n))…
- sym:386 total (tallyho/money.py:86-91)
- … and 33 more
