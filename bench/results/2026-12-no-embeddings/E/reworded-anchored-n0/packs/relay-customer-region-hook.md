## Task
# relay-customer-region · relay-customer-region · open
Goal: Shopper locations are not checked, so typos such as "us-ca" end up in the database. When a shopper is created, verify its location code and refuse a bad one with the package's validation exception, naming the location attribute.
Workspace: /home/op/bench-work/nb-e/ws/bfp5e2c-relay-customer-region-av-1/relay-customer-region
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
- rec:e8a2832c attempt, open: CouponBook stores codes as code.upper() and get() looks them up with code.strip().upper(). Indexing _by_code with the code as typed misses ' save10 ' or 'save10'.
  anchors: tallyho/pricing/coupons.py:CouponBook
- rec:e7471a6d decision, open: Event payloads carry money as integer minor units plus the currency co…
- rec:e20383b5 attempt, open: Splitting Money by multiplying with 1/n (total.times(Decimal(1) / n))…
- rec:ac10a37c intent, open: Earlier work on this code

## Code
- sym:6861 Coupon (tallyho/pricing/coupons.py:15-37)
  class Coupon:
- sym:6813 TallyError (tallyho/errors.py:4-5)
- sym:6935 _REGION (tallyho/validate.py:11-11)
- sym:6913 JsonFileStore._path (tallyho/store/jsonfile.py:20-23)
- sym:6933 _SKU (tallyho/validate.py:9-9)
- sym:6940 parse_quantity (tallyho/validate.py:34-42)
- sym:6831 Product (tallyho/models.py:23-35)
- sym:6886 rows_to_csv (tallyho/report/csv_export.py:18-23)
- sym:6833 Customer (tallyho/models.py:39-47)
- sym:6811 Config (tallyho/config.py:15-20)

---
tokens: 702/800
omitted 16 lower-ranked items (expand an id for detail):
- rec:a474d3b9 attempt, open: Taxing each line separately (taxes.tax per line) and rounding per line…
- rec:dee5a3ee attempt, open: list_page never returns more than max_page_size (100) records, whateve…
- rec:3c7a76f1 decision, open: Errors about customer data must not echo the rejected value: they are…
- rec:5367b14e attempt, open: Currencies have different minor units (JPY 0 decimals, KWD 3). A fixed…
- rec:06f2f07c decision, open: Product slugs are the slugified SKU and name together: MUG-1 "Blue mug…
- … and 11 more
