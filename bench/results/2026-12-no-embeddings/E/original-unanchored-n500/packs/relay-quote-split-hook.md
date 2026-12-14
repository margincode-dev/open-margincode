## Task
# relay-quote-split · relay-quote-split · open
Goal: Customers want to split a bill evenly between several payers. Add `Quote.split(parts)`, returning what each of the `parts` payers pays, as a list of Money. Raise ValidationError when parts is less than 1.
Workspace: /home/op/bench-work/nb-e/ws/bfp59a9-relay-quote-split-av-1/relay-quote-split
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
- rec:c4542a4a attempt, open: Splitting Money by multiplying with 1/n (total.times(Decimal(1) / n)) drops or adds cents, so the parts stop adding up to the total. Money.allocate(n) splits exactly.
- rec:6dd0a4b3 attempt, open: Taxing each line separately (taxes.tax per line) and rounding per line…

## Code
- sym:6191 Money.allocate (tallyho/money.py:63-68)
  def allocate(self, parts: int) -> list[Money]:
- sym:6183 Money (tallyho/money.py:22-83)
  class Money:
- sym:6213 Quote (tallyho/pricing/quote.py:16-27)
  class Quote:
- sym:6207 PercentDiscount (tallyho/pricing/discounts.py:27-35)
  class PercentDiscount(Discount):
- sym:6208 PercentDiscount.__post_init__ (tallyho/pricing/discounts.py:30-32)
- sym:6150 ValidationError (tallyho/errors.py:8-17)
- sym:6174 Order (tallyho/models.py:64-109)
  class Order:
- sym:6181 MINOR_UNITS (tallyho/money.py:11-11)
- sym:6161 Ledger (tallyho/ledger.py:24-53)
- sym:6164 Ledger.balances (tallyho/ledger.py:46-50)

---
tokens: 706/800
omitted 182 lower-ranked items (expand an id for detail):
- tallyho/events.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- rec:bff2f3b1 attempt, open: Wrapping `ValidationError` in a bare try/except with a retry loop hid…
- rec:8d9989f7 decision, open: New optional parameters of `ValidationError` are keyword-only (after *…
- rec:b3f7ddf5 note, open: Benchmarks for `ValidationError` are in a separate, manual job; the un…
- rec:57a81ec5 attempt, open: Wrapping `Money.allocate` in a bare try/except with a retry loop hid t…
- … and 176 more
