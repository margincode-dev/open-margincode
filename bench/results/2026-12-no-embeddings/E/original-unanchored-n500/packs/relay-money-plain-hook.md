## Task
# relay-money-plain · relay-money-plain · open
Goal: Report tables want amounts without the currency code. Add `Money.format_plain()`, returning the amount as text without the currency code, for example "12.34" for 12.34 USD.
Workspace: /home/op/bench-work/nb-e/ws/bfp59a9-relay-money-plain-av-1/relay-money-plain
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
- rec:f753382f attempt, open: Currencies have different minor units (JPY 0 decimals, KWD 3). A fixed :.2f or minor/100 prints 1200 yen as 12.00 and drops a KWD digit. Take the decimals from _exponent(currency).
- rec:610144a7 decision, open: Event payloads carry money as integer minor units plus the currency co…
- rec:a8304e04 attempt, open: Caching what `Money.__str__` returns in a module-level dict broke test…
- rec:9a6a6913 attempt, open: Replacing the loop in `Money` with a comprehension made it shorter but…

## Code
- sym:5696 Money.format (tallyho/money.py:77-80)
  def format(self) -> str:
- sym:5686 Money.of (tallyho/money.py:29-33)
- sym:5698 total (tallyho/money.py:86-91)
- sym:5685 Money (tallyho/money.py:22-83)
  class Money:
- sym:5721 default_tax_table (tallyho/pricing/tax.py:29-39)
  def default_tax_table() -> TaxTable:
- sym:5683 MINOR_UNITS (tallyho/money.py:11-11)
- sym:5700 Coupon.discount (tallyho/pricing/coupons.py:23-28)
- sym:5699 Coupon (tallyho/pricing/coupons.py:15-37)
- sym:5718 TaxTable (tallyho/pricing/tax.py:12-26)

---
tokens: 692/800
omitted 34 lower-ranked items (expand an id for detail):
- rec:f80b2c30 attempt, open: Adding type: ignore comments around `Money.of` to quiet the checker hi…
- rec:6378d34d attempt, open: Replacing the loop in `TaxTable.rate` with a comprehension made it sho…
- rec:d321189e attempt, open: Adding type: ignore comments around `Money.allocate` to quiet the chec…
- rec:ead1a990 attempt, open: Splitting Money by multiplying with 1/n (total.times(Decimal(1) / n))…
- rec:acc8697a attempt, open: Adding type: ignore comments around `Money._check` to quiet the checke…
- … and 29 more
