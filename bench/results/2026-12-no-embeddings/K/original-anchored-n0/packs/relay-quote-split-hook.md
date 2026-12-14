## Task
# relay-quote-split · relay-quote-split · open
Goal: Customers want to split a bill evenly between several payers. Add `Quote.split(parts)`, returning what each of the `parts` payers pays, as a list of Money. Raise ValidationError when parts is less than 1.
Workspace: /home/op/bench-work/nb-k/ws/bfp2bab-relay-quote-split-av-1/relay-quote-split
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
- rec:2cf3f03a attempt, open: Splitting Money by multiplying with 1/n (total.times(Decimal(1) / n)) drops or adds cents, so the parts stop adding up to the total. Money.allocate(n) splits exactly.
  anchors: tallyho/money.py:Money.allocate
- rec:f6aace4e decision, open: Errors about customer data must not echo the rejected value: they are…

## Code
- sym:1211 Money.allocate (tallyho/money.py:63-68)
- sym:1228 PercentDiscount.__post_init__ (tallyho/pricing/discounts.py:30-32)
- sym:1170 ValidationError (tallyho/errors.py:8-17)
  class ValidationError(TallyError):
- sym:1203 Money (tallyho/money.py:22-83)
- sym:1181 Ledger (tallyho/ledger.py:24-53)
- sym:1227 PercentDiscount (tallyho/pricing/discounts.py:27-35)
- sym:1233 Quote (tallyho/pricing/quote.py:16-27)
- sym:1234 Quote.lines (tallyho/pricing/quote.py:23-27)
- sym:1169 TallyError (tallyho/errors.py:4-5)
- sym:1182 Ledger.post (tallyho/ledger.py:28-35)
- sym:1174 NotFound (tallyho/errors.py:24-25)

---
tokens: 720/800
omitted 40 lower-ranked items (expand an id for detail):
- tallyho/events.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- rec:64d1df08 attempt, open: Currencies have different minor units (JPY 0 decimals, KWD 3). A fixed…
- rec:d34cfdd0 decision, open: A refund is booked as the exact reverse of the sale: the same three ac…
- rec:124e5f19 decision, open: Product slugs are the slugified SKU and name together: MUG-1 "Blue mug…
- sym:1188 Product.__post_init__ (tallyho/models.py:30-35)
- sym:1196 Order.add (tallyho/models.py:76-84)
- … and 33 more
