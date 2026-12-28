## Task
# relay-money-plain · relay-money-plain · open
Goal: Report tables want sums of cash shown bare. Add a `Money` method that gives the value as text with no ISO letters after it, for example "12.34" for 12.34 USD.
Workspace: /home/op/bench-work/nb-k/ws/bfp4899-relay-money-plain-av-1/relay-money-plain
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
- rec:e4dd3769 note, open: `TaxTable.tax` reads files as UTF-8 explicitly; the platform default encoding differs on the Windows build agents.
  anchors: tallyho/pricing/tax.py:TaxTable.tax
- rec:2e4366c1 attempt, open: Caching what `TaxTable.tax` returns in a module-level dict broke tests that expect a fresh value per case.
  anchors: tallyho/pricing/tax.py:TaxTable.tax
- rec:5b392958 attempt, open: Replacing the loop in `Money` with a comprehension made it shorter but…

## Code
- sym:12305 Ledger.record_sale (tallyho/ledger.py:37-44)
- sym:12325 Money (tallyho/money.py:22-83)
  class Money:
- sym:12363 _cell (tallyho/report/csv_export.py:11-15)
  def _cell(value: object) -> str:
- sym:12418 parse_quantity (tallyho/validate.py:34-42)
- sym:12409 summarize (tallyho/text.py:33-56)
- sym:12364 rows_to_csv (tallyho/report/csv_export.py:18-23)
- sym:12365 orders_to_csv (tallyho/report/csv_export.py:26-32)
- sym:12304 Ledger.post (tallyho/ledger.py:28-35)
- sym:12306 Ledger.balances (tallyho/ledger.py:46-50)

---
tokens: 711/800
omitted 171 lower-ranked items (expand an id for detail):
- tests/test_pricing.py
- tallyho/errors.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- rec:dfabbaeb decision, open: Tests for `Money` build their inputs with small factory helpers in con…
- rec:6145ac52 decision, open: Type hints on `Money` use the built-in generics (list[str], dict[str,…
- rec:fe77588b decision, open: Constants that `Money` depends on live at the top of its module in UPP…
- rec:6b3429f7 decision, open: New optional parameters of `Money` are keyword-only (after *), so call…
- … and 164 more
