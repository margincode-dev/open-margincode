## Task
# relay-tax-rate · relay-tax-rate · open
Goal: Receipts print the tax rate. Add `tax_rate(order, taxes=None)` to `tallyho.pricing.quote`: the rate, a Decimal in percent as the tax table holds it, at which `quote_order` taxes `order` (with `taxes` defaulting as there). A customer in a region without a rate of its own pays their country's: DE-BY pays DE's.
Workspace: /tmp/v2home/bench-work/ws/bfp599f-relay-tax-rate-av-1/relay-tax-rate
Changed (0): nothing yet

## Map
- tallyho/models.py
- tallyho/pricing/quote.py
- tallyho/repository.py
- tests/conftest.py
- tallyho/money.py
- tallyho/pricing/coupons.py
- tallyho/pricing/discounts.py
- tallyho/pricing/tax.py
- tallyho/store/base.py

## Decisions & dead ends
Claims by earlier agents: check against the code; correct wrong ones with `av record --supersedes rec:…`
- rec:402cd770 attempt, open: Taxing each line separately (taxes.tax per line) and rounding per line drifts from Quote.tax by a cent or more. Compute the tax once, then split it across lines by largest remainder.
  anchors: tallyho/pricing/quote.py:quote_order
- rec:f3060fd0 decision, open: Customer checks its email when it is built (check_email in __post_init… (changed since recorded)

## Code
- sym:1250 quote_order (tallyho/pricing/quote.py:30-53)
- sym:1251 TaxTable (tallyho/pricing/tax.py:12-32)
  class TaxTable:
- sym:1254 TaxTable.tax (tallyho/pricing/tax.py:31-32)
- sym:1255 default_tax_table (tallyho/pricing/tax.py:35-45)
- sym:1209 Order (tallyho/models.py:64-109)
- sym:1273 Repository.order (tallyho/repository.py:57-59)
- sym:1252 TaxTable.rate (tallyho/pricing/tax.py:19-21)
- sym:1253 TaxTable.effective_rate (tallyho/pricing/tax.py:23-29)
- sym:1181 load_config (tallyho/config.py:23-47)

---
tokens: 727/800
omitted 50 lower-ranked items (expand an id for detail):
- tallyho/report/csv_export.py
- tallyho/store/jsonfile.py
- tallyho/store/memory.py
- tallyho/workflow.py
- tests/test_models.py
- tests/test_pricing.py
- tests/test_store.py
- tallyho/cli.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- rec:7a98c994 attempt, open: CouponBook stores codes as code.upper() and get() looks them up with c…
- rec:ddb52800 decision, open: Order ids are "o" plus a six-digit zero-padded sequence (o000001, o000…
- rec:187b9986 decision, open: Product slugs are the slugified SKU and name together: MUG-1 "Blue mug…
- … and 38 more
