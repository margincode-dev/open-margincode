## Task
# relay-tax-included · relay-tax-included · open
Goal: Shelf prices include tax. Add `TaxTable.tax_included(gross, region)`: given `gross`, a price as Money that already includes the tax of `region`, return the part of it that is tax, as Money.
Workspace: /srv/bench-work/ws/bfp4268-relay-tax-included-av-1/relay-tax-included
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
- rec:275ee502 attempt, open: Taxing each line separately (taxes.tax per line) and rounding per line drifts from Quote.tax by a cent or more. Compute the tax once, then split it across lines by largest remainder.
  anchors: tallyho/pricing/quote.py:quote_order
- rec:fdc3d1a7 decision, open: TaxTable rates are percents: US-CA is Decimal("7.25"), not 0.0725. Tur… (changed since recorded)
- rec:2550eb6a attempt, open: Currencies have different minor units (JPY 0 decimals, KWD 3). A fixed…

## Code
- sym:459 TaxTable (tallyho/pricing/tax.py:12-26)
  class TaxTable:
- sym:461 TaxTable.tax (tallyho/pricing/tax.py:25-26)
- sym:460 TaxTable.rate (tallyho/pricing/tax.py:19-23)
- sym:462 default_tax_table (tallyho/pricing/tax.py:29-39)
- sym:458 quote_order (tallyho/pricing/quote.py:30-53)
- sym:389 Config (tallyho/config.py:15-20)
  class Config:
- sym:390 load_config (tallyho/config.py:23-47)
- sym:430 Money.__add__ (tallyho/money.py:45-47)
- sym:386 cmd_products (tallyho/cli.py:20-23)
- sym:431 Money.__sub__ (tallyho/money.py:49-51)

---
tokens: 688/800
omitted 17 lower-ranked items (expand an id for detail):
- rec:f8b1c892 attempt, open: Splitting Money by multiplying with 1/n (total.times(Decimal(1) / n))…
- rec:49a951bb attempt, open: CouponBook stores codes as code.upper() and get() looks them up with c…
- rec:99cab541 attempt, open: list_page never returns more than max_page_size (100) records, whateve…
- rec:922dc7aa decision, open: Event payloads carry money as integer minor units plus the currency co…
- rec:dca9448c decision, open: A refund is booked as the exact reverse of the sale: the same three ac…
- … and 12 more
