## Task
# relay-money-plain · relay-money-plain · open
Goal: Report tables want sums of cash shown bare. Add a `Money` method that gives the value as text with no ISO letters after it, for example "12.34" for 12.34 USD.
Workspace: /home/op/bench-work/nb-e/ws/bfp6277-relay-money-plain-av-1/relay-money-plain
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
- rec:d5b7abc5 note, open: `TaxTable.tax` reads files as UTF-8 explicitly; the platform default encoding differs on the Windows build agents.
  anchors: tallyho/pricing/tax.py:TaxTable.tax
- rec:e7c2f1da decision, open: A refund is booked as the exact reverse of the sale: the same three ac…
- rec:506caec9 attempt, open: Adding type: ignore comments around `Money.times` to quiet the checker…

## Code
- sym:9005 Money (tallyho/money.py:22-83)
  class Money:
- sym:9006 Money.of (tallyho/money.py:29-33)
- sym:9018 total (tallyho/money.py:86-91)
  def total(amounts, currency: str = "USD") -> Money:
- sym:8985 Ledger.record_sale (tallyho/ledger.py:37-44)
- sym:9003 MINOR_UNITS (tallyho/money.py:11-11)
- sym:9043 _cell (tallyho/report/csv_export.py:11-15)
  def _cell(value: object) -> str:
- sym:9041 default_tax_table (tallyho/pricing/tax.py:29-39)
- sym:9098 parse_quantity (tallyho/validate.py:34-42)
- sym:9016 Money.format (tallyho/money.py:77-80)

---
tokens: 705/800
omitted 181 lower-ranked items (expand an id for detail):
- tests/test_pricing.py
- tallyho/errors.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- rec:56dd45f4 attempt, open: Replacing the loop in `Money` with a comprehension made it shorter but…
- rec:4e9f0aea decision, open: Tests for `Money` build their inputs with small factory helpers in con…
- rec:7334c21a decision, open: Type hints on `Money` use the built-in generics (list[str], dict[str,…
- rec:11edd3fa decision, open: Constants that `Money` depends on live at the top of its module in UPP…
- … and 174 more
