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

## Code
- sym:11841 Coupon (tallyho/pricing/coupons.py:15-37)
  class Coupon:
- sym:11793 TallyError (tallyho/errors.py:4-5)
  class TallyError(Exception):
- sym:11913 _SKU (tallyho/validate.py:9-9)
  _SKU = re.compile(r"^[A-Z0-9][A-Z0-9-]{1,31}$")
- sym:11893 JsonFileStore._path (tallyho/store/jsonfile.py:20-23)
  def _path(self, collection: str) -> Path:
- sym:11811 Product (tallyho/models.py:23-35)
  class Product:
- sym:11920 parse_quantity (tallyho/validate.py:34-42)
  def parse_quantity(text: str) -> int:
- sym:11813 Customer (tallyho/models.py:39-47)
  class Customer:
- sym:11866 rows_to_csv (tallyho/report/csv_export.py:18-23)
  def rows_to_csv(headers: list[str], rows: list[list[object]]) -> str:
- sym:11791 Config (tallyho/config.py:15-20)
  class Config:
- sym:11842 Coupon.discount (tallyho/pricing/coupons.py:23-28)
  def discount(self, currency: str = "USD") -> Discount:
- sym:11870 product_from_record (tallyho/repository.py:19-21)
  def product_from_record(r: dict) -> Product:
- sym:11812 Product.__post_init__ (tallyho/models.py:30-35)
  def __post_init__(self) -> None:
- sym:11844 CouponBook (tallyho/pricing/coupons.py:40-63)
  class CouponBook:
- sym:11810 OrderStatus (tallyho/models.py:14-19)
  class OrderStatus(str, Enum):
- sym:11847 CouponBook.get (tallyho/pricing/coupons.py:49-50)
- sym:11794 ValidationError (tallyho/errors.py:8-17)
- sym:11894 JsonFileStore._load (tallyho/store/jsonfile.py:25-30)
- sym:11895 JsonFileStore._save (tallyho/store/jsonfile.py:32-37)
- sym:11919 require_positive (tallyho/validate.py:29-31)

---
tokens: 682/800
