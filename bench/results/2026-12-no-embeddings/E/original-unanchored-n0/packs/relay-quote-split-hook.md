## Task
# relay-quote-split · relay-quote-split · open
Goal: Customers want to split a bill evenly between several payers. Add `Quote.split(parts)`, returning what each of the `parts` payers pays, as a list of Money. Raise ValidationError when parts is less than 1.
Workspace: /home/op/bench-work/nb-e/ws/bfp5586-relay-quote-split-av-1/relay-quote-split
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
- rec:504a14db attempt, open: Splitting Money by multiplying with 1/n (total.times(Decimal(1) / n)) drops or adds cents, so the parts stop adding up to the total. Money.allocate(n) splits exactly.
- rec:e15ffbd4 attempt, open: Taxing each line separately (taxes.tax per line) and rounding per line…
- rec:b47bb2ef decision, open: Event payloads carry money as integer minor units plus the currency co…

## Code
- sym:4531 Money.allocate (tallyho/money.py:63-68)
  def allocate(self, parts: int) -> list[Money]:
- sym:4523 Money (tallyho/money.py:22-83)
  class Money:
- sym:4553 Quote (tallyho/pricing/quote.py:16-27)
  class Quote:
- sym:4547 PercentDiscount (tallyho/pricing/discounts.py:27-35)
  class PercentDiscount(Discount):
- sym:4548 PercentDiscount.__post_init__ (tallyho/pricing/discounts.py:30-32)
- sym:4490 ValidationError (tallyho/errors.py:8-17)
  class ValidationError(TallyError):
- sym:4514 Order (tallyho/models.py:64-109)
- sym:4521 MINOR_UNITS (tallyho/money.py:11-11)
- sym:4501 Ledger (tallyho/ledger.py:24-53)

---
tokens: 716/800
omitted 48 lower-ranked items (expand an id for detail):
- tallyho/events.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- rec:4353e8c7 attempt, open: Currencies have different minor units (JPY 0 decimals, KWD 3). A fixed…
- rec:9e218908 attempt, open: CouponBook stores codes as code.upper() and get() looks them up with c…
- rec:b9d4b45d attempt, open: list_page never returns more than max_page_size (100) records, whateve…
- rec:1038792d decision, open: Order ids are "o" plus a six-digit zero-padded sequence (o000001, o000…
- … and 42 more
