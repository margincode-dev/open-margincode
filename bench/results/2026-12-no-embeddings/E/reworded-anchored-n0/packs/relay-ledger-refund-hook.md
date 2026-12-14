## Task
# relay-ledger-refund · relay-ledger-refund · open
Goal: Money handed back to buyers must show in the books. Add a `Ledger` method with the arguments (on, purchase id, quote) that enters the repayment of a paid purchase whose takings went in through the ledger's existing method for takings.
Workspace: /home/op/bench-work/nb-e/ws/bfp5e2c-relay-ledger-refund-av-1/relay-ledger-refund
Changed (0): nothing yet

## Map
- tallyho/ledger.py
- tallyho/workflow.py
- tallyho/events.py
- tallyho/pricing/coupons.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)

## Decisions & dead ends
Claims by earlier agents: check against the code; correct wrong ones with `av record --supersedes rec:…`
- rec:e529e894 decision, open: Event payloads carry money as integer minor units plus the currency code: {"id": ..., "amount_minor": 4681, "currency": "USD"}. Never decimals or strings; consumers are in other languages.
  anchors: tallyho/workflow.py:Workflow
- rec:09022f58 attempt, open: list_page never returns more than max_page_size (100) records, whateve…
- rec:b5d499bc attempt, open: CouponBook stores codes as code.upper() and get() looks them up with c…

## Code
- sym:6991 Ledger (tallyho/ledger.py:24-53)
  class Ledger:
- sym:7112 Workflow.pay (tallyho/workflow.py:41-44)
- sym:6993 Ledger.record_sale (tallyho/ledger.py:37-44)
- sym:7108 Workflow (tallyho/workflow.py:23-50)
  class Workflow:
- sym:6990 Entry (tallyho/ledger.py:15-20)
- sym:6994 Ledger.balances (tallyho/ledger.py:46-50)
- sym:7004 Order (tallyho/models.py:64-109)
- sym:7043 Quote (tallyho/pricing/quote.py:16-27)
- sym:7001 OrderLine (tallyho/models.py:51-60)
- sym:7109 Workflow.__init__ (tallyho/workflow.py:24-27)

---
tokens: 705/800
omitted 12 lower-ranked items (expand an id for detail):
- rec:88153552 attempt, open: Taxing each line separately (taxes.tax per line) and rounding per line…
- rec:383d15b5 attempt, open: Splitting Money by multiplying with 1/n (total.times(Decimal(1) / n))…
- rec:c5411d42 attempt, open: Currencies have different minor units (JPY 0 decimals, KWD 3). A fixed…
- rec:5318907d decision, open: A refund is booked as the exact reverse of the sale: the same three ac…
- rec:9bfea269 decision, open: Order ids are "o" plus a six-digit zero-padded sequence (o000001, o000…
- … and 7 more
