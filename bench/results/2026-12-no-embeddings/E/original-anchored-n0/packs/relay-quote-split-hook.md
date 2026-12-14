## Task
# relay-quote-split · relay-quote-split · open
Goal: Customers want to split a bill evenly between several payers. Add `Quote.split(parts)`, returning what each of the `parts` payers pays, as a list of Money. Raise ValidationError when parts is less than 1.
Workspace: /home/op/bench-work/nb-e/ws/bfp4ccd-relay-quote-split-av-1/relay-quote-split
Changed (0): nothing yet

## Map
- tallyho/errors.py
- tallyho/ledger.py
- tallyho/models.py
- tallyho/money.py
- tallyho/pricing/coupons.py
- tallyho/pricing/discounts.py
- tallyho/store/jsonfile.py
- tallyho/store/memory.py
- tallyho/validate.py
- tallyho/workflow.py
- tests/test_models.py

## Decisions & dead ends
Claims by earlier agents: check against the code; correct wrong ones with `av record --supersedes rec:…`
- rec:3f0d586b attempt, open: Splitting Money by multiplying with 1/n (total.times(Decimal(1) / n)) drops or adds cents, so the parts stop adding up to the total. Money.allocate(n) splits exactly.
  anchors: tallyho/money.py:Money.allocate
- rec:bed13041 attempt, open: Taxing each line separately (taxes.tax per line) and rounding per line…
- rec:06578cdc decision, open: Event payloads carry money as integer minor units plus the currency co…

## Code
- sym:1211 Money.allocate (tallyho/money.py:63-68)
  def allocate(self, parts: int) -> list[Money]:
- sym:1203 Money (tallyho/money.py:22-83)
  class Money:
- sym:1233 Quote (tallyho/pricing/quote.py:16-27)
  class Quote:
- sym:1227 PercentDiscount (tallyho/pricing/discounts.py:27-35)
- sym:1228 PercentDiscount.__post_init__ (tallyho/pricing/discounts.py:30-32)
- sym:1170 ValidationError (tallyho/errors.py:8-17)
- sym:1194 Order (tallyho/models.py:64-109)
- sym:1201 MINOR_UNITS (tallyho/money.py:11-11)
- sym:1181 Ledger (tallyho/ledger.py:24-53)

---
tokens: 705/800
omitted 48 lower-ranked items (expand an id for detail):
- tallyho/events.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- rec:c07e7b0a decision, open: Errors about customer data must not echo the rejected value: they are…
- rec:b9314ff6 attempt, open: Currencies have different minor units (JPY 0 decimals, KWD 3). A fixed…
- rec:4fe227f7 attempt, open: CouponBook stores codes as code.upper() and get() looks them up with c…
- rec:bbfca200 attempt, open: list_page never returns more than max_page_size (100) records, whateve…
- … and 42 more
