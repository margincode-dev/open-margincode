## Task
# relay-money-plain · relay-money-plain · open
Goal: Report tables want sums of cash shown bare. Add a `Money` method that gives the value as text with no ISO letters after it, for example "12.34" for 12.34 USD.
Workspace: /home/op/bench-work/nb-e/ws/bfp6b19-relay-money-plain-av-1/relay-money-plain
Changed (0): nothing yet

## Map
- tallyho/money.py
- tallyho/ledger.py
- tallyho/models.py
- tallyho/pricing/coupons.py
- tallyho/pricing/discounts.py
- tallyho/pricing/quote.py
- tallyho/pricing/tax.py
- tallyho/repository.py
- tests/conftest.py
- tests/test_money.py

## Decisions & dead ends
Claims by earlier agents: check against the code; correct wrong ones with `av record --supersedes rec:…`
- rec:6d36162c decision, open: Event payloads carry money as integer minor units plus the currency code: {"id": ..., "amount_minor": 4681, "currency": "USD"}. Never decimals or strings; consumers are in other languages.
- rec:c2eedb72 decision, open: New optional parameters of `Money.format` are keyword-only (after *),…
- rec:746a0955 attempt, open: Replacing the loop in `Money` with a comprehension made it shorter but…

## Code
- sym:12325 Money (tallyho/money.py:22-83)
  class Money:
- sym:12326 Money.of (tallyho/money.py:29-33)
- sym:12338 total (tallyho/money.py:86-91)
- sym:12305 Ledger.record_sale (tallyho/ledger.py:37-44)
- sym:12323 MINOR_UNITS (tallyho/money.py:11-11)
- sym:12363 _cell (tallyho/report/csv_export.py:11-15)
  def _cell(value: object) -> str:
- sym:12361 default_tax_table (tallyho/pricing/tax.py:29-39)
- sym:12418 parse_quantity (tallyho/validate.py:34-42)
- sym:12336 Money.format (tallyho/money.py:77-80)
- sym:12409 summarize (tallyho/text.py:33-56)

---
tokens: 707/800
omitted 179 lower-ranked items (expand an id for detail):
- tests/test_pricing.py
- tallyho/errors.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- rec:b12957ff decision, open: Constants that `Money` depends on live at the top of its module in UPP…
- rec:6fd34617 decision, open: New optional parameters of `Money` are keyword-only (after *), so call…
- rec:72ce3445 decision, open: Type hints on `Money` use the built-in generics (list[str], dict[str,…
- rec:87e9411b note, open: `Money` reads files as UTF-8 explicitly; the platform default encoding…
- … and 172 more
