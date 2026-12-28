## Task
# relay-money-plain · relay-money-plain · open
Goal: Report tables want sums of cash shown bare. Add a `Money` method that gives the value as text with no ISO letters after it, for example "12.34" for 12.34 USD.
Workspace: /home/op/bench-work/nb-k/ws/bfp4058-relay-money-plain-av-1/relay-money-plain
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
- rec:0def9741 note, open: `TaxTable.tax` reads files as UTF-8 explicitly; the platform default encoding differs on the Windows build agents.
  anchors: tallyho/pricing/tax.py:TaxTable.tax
- rec:d42ffa35 decision, open: A refund is booked as the exact reverse of the sale: the same three ac…
- rec:80fe0953 attempt, open: Replacing the loop in `Money` with a comprehension made it shorter but…

## Code
- sym:8985 Ledger.record_sale (tallyho/ledger.py:37-44)
  def record_sale(self, on: date, order_id: str, quote: Quote) -> None:
- sym:9005 Money (tallyho/money.py:22-83)
- sym:9043 _cell (tallyho/report/csv_export.py:11-15)
- sym:9098 parse_quantity (tallyho/validate.py:34-42)
- sym:9089 summarize (tallyho/text.py:33-56)
- sym:9044 rows_to_csv (tallyho/report/csv_export.py:18-23)
- sym:9045 orders_to_csv (tallyho/report/csv_export.py:26-32)
- sym:8984 Ledger.post (tallyho/ledger.py:28-35)
- sym:8986 Ledger.balances (tallyho/ledger.py:46-50)
- sym:8972 ValidationError (tallyho/errors.py:8-17)

---
tokens: 706/800
omitted 175 lower-ranked items (expand an id for detail):
- tests/test_pricing.py
- tallyho/errors.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- rec:e83fbb38 decision, open: Tests for `Money` build their inputs with small factory helpers in con…
- rec:c2099649 decision, open: Type hints on `Money` use the built-in generics (list[str], dict[str,…
- rec:4059e890 decision, open: Constants that `Money` depends on live at the top of its module in UPP…
- rec:e559fc23 decision, open: New optional parameters of `Money` are keyword-only (after *), so call…
- … and 168 more
