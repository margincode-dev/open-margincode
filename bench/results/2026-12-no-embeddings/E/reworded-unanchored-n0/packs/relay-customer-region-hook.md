## Task
# relay-customer-region · relay-customer-region · open
Goal: Shopper locations are not checked, so typos such as "us-ca" end up in the database. When a shopper is created, verify its location code and refuse a bad one with the package's validation exception, naming the location attribute.
Workspace: /home/op/bench-work/nb-e/ws/bfp66f5-relay-customer-region-av-1/relay-customer-region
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
- rec:80b335c7 attempt, open: CouponBook stores codes as code.upper() and get() looks them up with code.strip().upper(). Indexing _by_code with the code as typed misses ' save10 ' or 'save10'.
- rec:8fdb94b6 decision, open: Event payloads carry money as integer minor units plus the currency co…
- rec:e33e3732 attempt, open: Splitting Money by multiplying with 1/n (total.times(Decimal(1) / n))…
- rec:1336d7b4 intent, open: Earlier work on this code

## Code
- sym:10181 Coupon (tallyho/pricing/coupons.py:15-37)
  class Coupon:
- sym:10133 TallyError (tallyho/errors.py:4-5)
  class TallyError(Exception):
- sym:10255 _REGION (tallyho/validate.py:11-11)
- sym:10233 JsonFileStore._path (tallyho/store/jsonfile.py:20-23)
- sym:10253 _SKU (tallyho/validate.py:9-9)
- sym:10260 parse_quantity (tallyho/validate.py:34-42)
- sym:10151 Product (tallyho/models.py:23-35)
  class Product:
- sym:10206 rows_to_csv (tallyho/report/csv_export.py:18-23)
- sym:10153 Customer (tallyho/models.py:39-47)
  class Customer:
- sym:10131 Config (tallyho/config.py:15-20)

---
tokens: 697/800
omitted 16 lower-ranked items (expand an id for detail):
- rec:33b6c9e1 attempt, open: Taxing each line separately (taxes.tax per line) and rounding per line…
- rec:9246190b attempt, open: list_page never returns more than max_page_size (100) records, whateve…
- rec:294abecf decision, open: Errors about customer data must not echo the rejected value: they are…
- rec:e6c34a29 attempt, open: Currencies have different minor units (JPY 0 decimals, KWD 3). A fixed…
- rec:005263cb decision, open: Product slugs are the slugified SKU and name together: MUG-1 "Blue mug…
- … and 11 more
