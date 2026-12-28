## Task
# relay-customer-region · relay-customer-region · open
Goal: Customer regions are never checked, so typos such as "us-ca" end up in the store. Validate the region when a Customer is created and raise ValidationError (with field "region") for an invalid one.
Workspace: /home/op/bench-work/nb-e/ws/bfp4ccd-relay-customer-region-av-1/relay-customer-region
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

## Decisions & dead ends
Claims by earlier agents: check against the code; correct wrong ones with `av record --supersedes rec:…`
- rec:74577ed6 decision, open: Errors about customer data must not echo the rejected value: they are logged and sent to support. Say what is wrong ("invalid region"), set field=, never include the value.
  anchors: tallyho/validate.py:check_region
- rec:d5477c41 attempt, open: Splitting Money by multiplying with 1/n (total.times(Decimal(1) / n))…
- rec:aabc2d68 attempt, open: CouponBook stores codes as code.upper() and get() looks them up with c…

## Code
- sym:298 check_region (tallyho/validate.py:24-26)
- sym:300 parse_quantity (tallyho/validate.py:34-42)
- sym:296 check_sku (tallyho/validate.py:14-16)
- sym:297 check_email (tallyho/validate.py:19-21)
- sym:299 require_positive (tallyho/validate.py:29-31)
- sym:192 Product.__post_init__ (tallyho/models.py:30-35)
- sym:174 ValidationError (tallyho/errors.py:8-17)
  class ValidationError(TallyError):
- sym:198 Order (tallyho/models.py:64-109)
- sym:191 Product (tallyho/models.py:23-35)
- sym:295 _REGION (tallyho/validate.py:11-11)
- sym:193 Customer (tallyho/models.py:39-47)

---
tokens: 713/800
omitted 48 lower-ranked items (expand an id for detail):
- tests/test_models.py
- tallyho/events.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- rec:88b91c1a attempt, open: Currencies have different minor units (JPY 0 decimals, KWD 3). A fixed…
- rec:e470934e attempt, open: Taxing each line separately (taxes.tax per line) and rounding per line…
- rec:8db4722a decision, open: Product slugs are the slugified SKU and name together: MUG-1 "Blue mug…
- rec:c509dc73 attempt, open: list_page never returns more than max_page_size (100) records, whateve…
- … and 41 more
