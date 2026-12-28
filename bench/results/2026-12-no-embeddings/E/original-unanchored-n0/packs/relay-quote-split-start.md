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

## Code
- sym:4501 Ledger (tallyho/ledger.py:24-53)
  class Ledger:
- sym:4531 Money.allocate (tallyho/money.py:63-68)
  def allocate(self, parts: int) -> list[Money]:
- sym:4548 PercentDiscount.__post_init__ (tallyho/pricing/discounts.py:30-32)
  def __post_init__(self) -> None:
- sym:4490 ValidationError (tallyho/errors.py:8-17)
  class ValidationError(TallyError):
- sym:4514 Order (tallyho/models.py:64-109)
  class Order:
- sym:4523 Money (tallyho/money.py:22-83)
  class Money:
- sym:4511 OrderLine (tallyho/models.py:51-60)
- sym:4507 Product (tallyho/models.py:23-35)
- sym:4500 Entry (tallyho/ledger.py:15-20)
- sym:4493 CurrencyMismatch (tallyho/errors.py:20-21)
- sym:4504 Ledger.balances (tallyho/ledger.py:46-50)
- sym:4547 PercentDiscount (tallyho/pricing/discounts.py:27-35)
- sym:4553 Quote (tallyho/pricing/quote.py:16-27)
- sym:4487 Config (tallyho/config.py:15-20)
- sym:4554 Quote.lines (tallyho/pricing/quote.py:23-27)

---
tokens: 708/800
omitted 35 lower-ranked items (expand an id for detail):
- tallyho/events.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- sym:4489 TallyError (tallyho/errors.py:4-5)
- sym:4502 Ledger.post (tallyho/ledger.py:28-35)
- sym:4508 Product.__post_init__ (tallyho/models.py:30-35)
- sym:4516 Order.add (tallyho/models.py:76-84)
- sym:4517 Order.remove (tallyho/models.py:86-89)
- sym:4522 _exponent (tallyho/money.py:14-18)
- sym:4538 Coupon.discount (tallyho/pricing/coupons.py:23-28)
- … and 26 more
