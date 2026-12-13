## Task
# relay-tax-rate · relay-tax-rate · open
Goal: Receipts print the tax rate. Add `tax_rate(order, taxes=None)` to `tallyho.pricing.quote`: the rate, a Decimal in percent as the tax table holds it, at which `quote_order` taxes `order` (with `taxes` defaulting as there). A customer in a region without a rate of its own pays their country's: DE-BY pays DE's.
Workspace: /tmp/v2home/bench-work/ws/bfp5d3d-relay-tax-rate-av-1/relay-tax-rate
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

## Decisions & dead ends
Claims by earlier agents: check against the code; correct wrong ones with `av record --supersedes rec:…`
- rec:5060122f attempt, open: Taxing each line separately (taxes.tax per line) and rounding per line drifts from Quote.tax by a cent or more. Compute the tax once, then split it across lines by largest remainder.
  anchors: tallyho/pricing/quote.py:quote_order
- rec:cc3458c4 decision, open: Customer checks its email when it is built (check_email in __post_init… (changed since recorded)

## Code
- sym:2895 quote_order (tallyho/pricing/quote.py:30-53)
- sym:2896 TaxTable (tallyho/pricing/tax.py:12-32)
  class TaxTable:
- sym:2899 TaxTable.tax (tallyho/pricing/tax.py:31-32)
- sym:2900 default_tax_table (tallyho/pricing/tax.py:35-45)
- sym:2854 Order (tallyho/models.py:64-109)
  class Order:
- sym:2918 Repository.order (tallyho/repository.py:57-59)
- sym:2897 TaxTable.rate (tallyho/pricing/tax.py:19-21)
- sym:2898 TaxTable.effective_rate (tallyho/pricing/tax.py:23-29)
- sym:2826 load_config (tallyho/config.py:23-47)

---
tokens: 707/800
omitted 51 lower-ranked items (expand an id for detail):
- tallyho/report/csv_export.py
- tallyho/store/base.py
- tallyho/store/jsonfile.py
- tallyho/store/memory.py
- tallyho/workflow.py
- tests/test_models.py
- tests/test_pricing.py
- tests/test_store.py
- tallyho/cli.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- rec:8c44f8c6 attempt, open: CouponBook stores codes as code.upper() and get() looks them up with c…
- rec:f7cb418f decision, open: Order ids are "o" plus a six-digit zero-padded sequence (o000001, o000…
- … and 39 more
