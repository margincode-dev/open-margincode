## Task
# relay-quote-split · relay-quote-split · open
Goal: Customers want to split a bill evenly between several payers. Add `Quote.split(parts)`, returning what each of the `parts` payers pays, as a list of Money. Raise ValidationError when parts is less than 1.
Workspace: /home/op/bench-work/nb-k/ws/bfp3409-relay-quote-split-av-1/relay-quote-split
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

## Code
- sym:4531 Money.allocate (tallyho/money.py:63-68)
  def allocate(self, parts: int) -> list[Money]:
- sym:4548 PercentDiscount.__post_init__ (tallyho/pricing/discounts.py:30-32)
  def __post_init__(self) -> None:
- sym:4490 ValidationError (tallyho/errors.py:8-17)
  class ValidationError(TallyError):
- sym:4523 Money (tallyho/money.py:22-83)
  class Money:
- sym:4501 Ledger (tallyho/ledger.py:24-53)
  class Ledger:
- sym:4547 PercentDiscount (tallyho/pricing/discounts.py:27-35)
  class PercentDiscount(Discount):
- sym:4553 Quote (tallyho/pricing/quote.py:16-27)
  class Quote:
- sym:4554 Quote.lines (tallyho/pricing/quote.py:23-27)
- sym:4489 TallyError (tallyho/errors.py:4-5)
- sym:4502 Ledger.post (tallyho/ledger.py:28-35)
- sym:4508 Product.__post_init__ (tallyho/models.py:30-35)
- sym:4516 Order.add (tallyho/models.py:76-84)
- sym:4517 Order.remove (tallyho/models.py:86-89)
- sym:4522 _exponent (tallyho/money.py:14-18)

---
tokens: 715/800
omitted 34 lower-ranked items (expand an id for detail):
- tallyho/events.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- sym:4538 Coupon.discount (tallyho/pricing/coupons.py:23-28)
- sym:4589 JsonFileStore._path (tallyho/store/jsonfile.py:20-23)
- sym:4592 JsonFileStore.put (tallyho/store/jsonfile.py:39-45)
- sym:4593 JsonFileStore.put_many (tallyho/store/jsonfile.py:47-54)
- sym:4599 MemoryStore.put (tallyho/store/memory.py:18-26)
- sym:4612 check_sku (tallyho/validate.py:14-16)
- sym:4613 check_email (tallyho/validate.py:19-21)
- … and 25 more
