## Task
# relay-customer-region · relay-customer-region · open
Goal: Shopper locations are not checked, so typos such as "us-ca" end up in the database. When a shopper is created, verify its location code and refuse a bad one with the package's validation exception, naming the location attribute.
Workspace: /home/op/bench-work/nb-e/ws/bfp6277-relay-customer-region-av-1/relay-customer-region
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
- rec:f5741263 attempt, open: CouponBook stores codes as code.upper() and get() looks them up with code.strip().upper(). Indexing _by_code with the code as typed misses ' save10 ' or 'save10'.
  anchors: tallyho/pricing/coupons.py:CouponBook
- rec:bbad88af decision, open: Event payloads carry money as integer minor units plus the currency co…
- rec:09a2869b attempt, open: Adding type: ignore comments around `Repository.products` to quiet the…
- rec:f9bccd9e attempt, open: Adding type: ignore comments around the `validate` module to quiet the…

## Code
- sym:8521 Coupon (tallyho/pricing/coupons.py:15-37)
  class Coupon:
- sym:8473 TallyError (tallyho/errors.py:4-5)
- sym:8595 _REGION (tallyho/validate.py:11-11)
- sym:8573 JsonFileStore._path (tallyho/store/jsonfile.py:20-23)
- sym:8593 _SKU (tallyho/validate.py:9-9)
- sym:8600 parse_quantity (tallyho/validate.py:34-42)
- sym:8491 Product (tallyho/models.py:23-35)
- sym:8546 rows_to_csv (tallyho/report/csv_export.py:18-23)
- sym:8493 Customer (tallyho/models.py:39-47)
- sym:8471 Config (tallyho/config.py:15-20)

---
tokens: 687/800
omitted 37 lower-ranked items (expand an id for detail):
- rec:c19edcdd attempt, open: Wrapping `CouponBook.add` in a bare try/except with a retry loop hid t…
- rec:0c689f64 attempt, open: Adding type: ignore comments around `Repository.product` to quiet the…
- rec:6fc2ee5d attempt, open: Adding type: ignore comments around `OrderStatus` to quiet the checker…
- rec:06108414 attempt, open: Adding type: ignore comments around `JsonFileStore` to quiet the check…
- rec:25e25cfd attempt, open: Tried calling `check_sku` twice to force a refresh; the second call re…
- … and 32 more
