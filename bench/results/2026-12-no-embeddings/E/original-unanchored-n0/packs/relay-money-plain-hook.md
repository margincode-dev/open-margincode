## Task
# relay-money-plain · relay-money-plain · open
Goal: Report tables want amounts without the currency code. Add `Money.format_plain()`, returning the amount as text without the currency code, for example "12.34" for 12.34 USD.
Workspace: /home/op/bench-work/nb-e/ws/bfp5586-relay-money-plain-av-1/relay-money-plain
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
- rec:2f669527 decision, open: Event payloads carry money as integer minor units plus the currency co…
- rec:0b71e511 attempt, open: Currencies have different minor units (JPY 0 decimals, KWD 3). A fixed :.2f or minor/100 prints 1200 yen as 12.00 and drops a KWD digit. Take the decimals from _exponent(currency).
- rec:807fd201 attempt, open: Splitting Money by multiplying with 1/n (total.times(Decimal(1) / n))…
- rec:9ea8ec8b decision, open: Errors about customer data must not echo the rejected value: they are…

## Code
- sym:4036 Money.format (tallyho/money.py:77-80)
  def format(self) -> str:
- sym:4026 Money.of (tallyho/money.py:29-33)
- sym:4038 total (tallyho/money.py:86-91)
- sym:4025 Money (tallyho/money.py:22-83)
  class Money:
- sym:4061 default_tax_table (tallyho/pricing/tax.py:29-39)
- sym:4023 MINOR_UNITS (tallyho/money.py:11-11)
- sym:4040 Coupon.discount (tallyho/pricing/coupons.py:23-28)
- sym:4039 Coupon (tallyho/pricing/coupons.py:15-37)
  class Coupon:
- sym:4058 TaxTable (tallyho/pricing/tax.py:12-26)
  class TaxTable:

---
tokens: 700/800
omitted 13 lower-ranked items (expand an id for detail):
- rec:9b3ea185 attempt, open: Taxing each line separately (taxes.tax per line) and rounding per line…
- rec:caf1c2d4 attempt, open: CouponBook stores codes as code.upper() and get() looks them up with c…
- rec:4df11321 attempt, open: list_page never returns more than max_page_size (100) records, whateve…
- rec:fdc6d104 decision, open: A refund is booked as the exact reverse of the sale: the same three ac…
- rec:fd5e5c24 decision, open: Order ids are "o" plus a six-digit zero-padded sequence (o000001, o000…
- … and 8 more
