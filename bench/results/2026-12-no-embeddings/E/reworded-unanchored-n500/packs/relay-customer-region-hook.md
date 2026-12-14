## Task
# relay-customer-region · relay-customer-region · open
Goal: Shopper locations are not checked, so typos such as "us-ca" end up in the database. When a shopper is created, verify its location code and refuse a bad one with the package's validation exception, naming the location attribute.
Workspace: /home/op/bench-work/nb-e/ws/bfp6b19-relay-customer-region-av-1/relay-customer-region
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
- rec:50927432 attempt, open: CouponBook stores codes as code.upper() and get() looks them up with code.strip().upper(). Indexing _by_code with the code as typed misses ' save10 ' or 'save10'.
- rec:ddedd382 decision, open: Event payloads carry money as integer minor units plus the currency co…
- rec:7e844380 attempt, open: Adding type: ignore comments around `Repository.products` to quiet the…
- rec:7dbda135 attempt, open: Adding type: ignore comments around the `validate` module to quiet the checker hid a real Optional bug two callers up.
  anchors: tallyho/validate.py

## Code
- sym:11841 Coupon (tallyho/pricing/coupons.py:15-37)
  class Coupon:
- sym:11793 TallyError (tallyho/errors.py:4-5)
- sym:11915 _REGION (tallyho/validate.py:11-11)
- sym:11893 JsonFileStore._path (tallyho/store/jsonfile.py:20-23)
- sym:11913 _SKU (tallyho/validate.py:9-9)
- sym:11920 parse_quantity (tallyho/validate.py:34-42)
- sym:11811 Product (tallyho/models.py:23-35)
- sym:11866 rows_to_csv (tallyho/report/csv_export.py:18-23)
- sym:11813 Customer (tallyho/models.py:39-47)
- sym:11791 Config (tallyho/config.py:15-20)

---
tokens: 689/800
omitted 37 lower-ranked items (expand an id for detail):
- rec:6b22be26 attempt, open: Wrapping `CouponBook.add` in a bare try/except with a retry loop hid t…
- rec:d407e0c0 attempt, open: Adding type: ignore comments around `Repository.product` to quiet the…
- rec:6842e3a6 attempt, open: Adding type: ignore comments around `OrderStatus` to quiet the checker…
- rec:073b028d attempt, open: Adding type: ignore comments around `JsonFileStore` to quiet the check…
- rec:6015fd98 attempt, open: Tried calling `check_sku` twice to force a refresh; the second call re…
- … and 32 more
