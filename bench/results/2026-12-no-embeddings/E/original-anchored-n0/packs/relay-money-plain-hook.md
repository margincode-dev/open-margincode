## Task
# relay-money-plain · relay-money-plain · open
Goal: Report tables want amounts without the currency code. Add `Money.format_plain()`, returning the amount as text without the currency code, for example "12.34" for 12.34 USD.
Workspace: /home/op/bench-work/nb-e/ws/bfp4ccd-relay-money-plain-av-1/relay-money-plain
Changed (0): nothing yet

## Map
- repo map (35 files):
  .gitignore
  README.md
  pyproject.toml
  tallyho/ (25 files)
  tests/ (7 files)

## Decisions & dead ends
Claims by earlier agents: check against the code; correct wrong ones with `av record --supersedes rec:…`
- rec:631f7a3b decision, open: Event payloads carry money as integer minor units plus the currency code: {"id": ..., "amount_minor": 4681, "currency": "USD"}. Never decimals or strings; consumers are in other languages.
  anchors: tallyho/workflow.py:Workflow
- rec:ecccc8ff attempt, open: Currencies have different minor units (JPY 0 decimals, KWD 3). A fixed…
- rec:fe58ad3d attempt, open: Splitting Money by multiplying with 1/n (total.times(Decimal(1) / n))…
- rec:6a042a41 intent, open: Earlier work on this code

## Code
- sym:716 Money.format (tallyho/money.py:77-80)
  def format(self) -> str:
- sym:706 Money.of (tallyho/money.py:29-33)
- sym:718 total (tallyho/money.py:86-91)
- sym:705 Money (tallyho/money.py:22-83)
- sym:741 default_tax_table (tallyho/pricing/tax.py:29-39)
- sym:703 MINOR_UNITS (tallyho/money.py:11-11)
- sym:720 Coupon.discount (tallyho/pricing/coupons.py:23-28)
- sym:719 Coupon (tallyho/pricing/coupons.py:15-37)
- sym:738 TaxTable (tallyho/pricing/tax.py:12-26)
- sym:734 apply_discounts (tallyho/pricing/discounts.py:46-67)

---
tokens: 694/800
omitted 12 lower-ranked items (expand an id for detail):
- rec:65f1f179 attempt, open: Taxing each line separately (taxes.tax per line) and rounding per line…
- rec:3e0cd2e3 attempt, open: CouponBook stores codes as code.upper() and get() looks them up with c…
- rec:e6a46912 attempt, open: list_page never returns more than max_page_size (100) records, whateve…
- rec:66f42d7e decision, open: Errors about customer data must not echo the rejected value: they are…
- rec:b7bd1a10 decision, open: A refund is booked as the exact reverse of the sale: the same three ac…
- … and 7 more
