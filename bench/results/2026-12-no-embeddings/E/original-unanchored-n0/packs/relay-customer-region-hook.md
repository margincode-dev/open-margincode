## Task
# relay-customer-region · relay-customer-region · open
Goal: Customer regions are never checked, so typos such as "us-ca" end up in the store. Validate the region when a Customer is created and raise ValidationError (with field "region") for an invalid one.
Workspace: /home/op/bench-work/nb-e/ws/bfp5586-relay-customer-region-av-1/relay-customer-region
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
- rec:5842d478 decision, open: Errors about customer data must not echo the rejected value: they are logged and sent to support. Say what is wrong ("invalid region"), set field=, never include the value.
- rec:5dc48b94 attempt, open: Splitting Money by multiplying with 1/n (total.times(Decimal(1) / n)) drops or adds cents, so the parts stop adding up to the total. Money.allocate(n) splits exactly.
- rec:dd26d16f attempt, open: CouponBook stores codes as code.upper() and get() looks them up with c…

## Code
- sym:3618 check_region (tallyho/validate.py:24-26)
- sym:3620 parse_quantity (tallyho/validate.py:34-42)
- sym:3616 check_sku (tallyho/validate.py:14-16)
- sym:3617 check_email (tallyho/validate.py:19-21)
- sym:3619 require_positive (tallyho/validate.py:29-31)
- sym:3512 Product.__post_init__ (tallyho/models.py:30-35)
- sym:3494 ValidationError (tallyho/errors.py:8-17)
- sym:3518 Order (tallyho/models.py:64-109)
  class Order:
- sym:3511 Product (tallyho/models.py:23-35)
- sym:3615 _REGION (tallyho/validate.py:11-11)

---
tokens: 714/800
omitted 49 lower-ranked items (expand an id for detail):
- tests/test_models.py
- tallyho/events.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- rec:4ea5b1b3 attempt, open: Taxing each line separately (taxes.tax per line) and rounding per line…
- rec:fd1583b3 attempt, open: list_page never returns more than max_page_size (100) records, whateve…
- rec:c98fca43 attempt, open: Currencies have different minor units (JPY 0 decimals, KWD 3). A fixed…
- rec:99d6d8d9 decision, open: Event payloads carry money as integer minor units plus the currency co…
- … and 42 more
