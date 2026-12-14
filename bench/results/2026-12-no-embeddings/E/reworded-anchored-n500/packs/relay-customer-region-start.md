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
    __init__.py
    cli.py
    config.py
    errors.py
    events.py
    ledger.py
    models.py
    money.py
    … +7 more
  tests/ (7 files)
    conftest.py
    test_models.py
    test_money.py
    test_pricing.py
    test_report.py
    test_store.py
    test_text.py

## Code
- sym:8521 Coupon (tallyho/pricing/coupons.py:15-37)
  class Coupon:
- sym:8473 TallyError (tallyho/errors.py:4-5)
  class TallyError(Exception):
- sym:8593 _SKU (tallyho/validate.py:9-9)
  _SKU = re.compile(r"^[A-Z0-9][A-Z0-9-]{1,31}$")
- sym:8573 JsonFileStore._path (tallyho/store/jsonfile.py:20-23)
  def _path(self, collection: str) -> Path:
- sym:8491 Product (tallyho/models.py:23-35)
  class Product:
- sym:8600 parse_quantity (tallyho/validate.py:34-42)
  def parse_quantity(text: str) -> int:
- sym:8493 Customer (tallyho/models.py:39-47)
  class Customer:
- sym:8546 rows_to_csv (tallyho/report/csv_export.py:18-23)
- sym:8471 Config (tallyho/config.py:15-20)
- sym:8522 Coupon.discount (tallyho/pricing/coupons.py:23-28)
- sym:8550 product_from_record (tallyho/repository.py:19-21)
- sym:8492 Product.__post_init__ (tallyho/models.py:30-35)
- sym:8524 CouponBook (tallyho/pricing/coupons.py:40-63)
- sym:8490 OrderStatus (tallyho/models.py:14-19)
- sym:8527 CouponBook.get (tallyho/pricing/coupons.py:49-50)
- sym:8474 ValidationError (tallyho/errors.py:8-17)
- sym:8574 JsonFileStore._load (tallyho/store/jsonfile.py:25-30)
- sym:8575 JsonFileStore._save (tallyho/store/jsonfile.py:32-37)
- sym:8599 require_positive (tallyho/validate.py:29-31)

---
tokens: 683/800
