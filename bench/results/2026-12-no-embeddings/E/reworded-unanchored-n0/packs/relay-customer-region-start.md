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

## Code
- sym:10133 TallyError (tallyho/errors.py:4-5)
  class TallyError(Exception):
- sym:10151 Product (tallyho/models.py:23-35)
  class Product:
- sym:10153 Customer (tallyho/models.py:39-47)
  class Customer:
- sym:10233 JsonFileStore._path (tallyho/store/jsonfile.py:20-23)
  def _path(self, collection: str) -> Path:
- sym:10131 Config (tallyho/config.py:15-20)
  class Config:
- sym:10260 parse_quantity (tallyho/validate.py:34-42)
  def parse_quantity(text: str) -> int:
- sym:10152 Product.__post_init__ (tallyho/models.py:30-35)
  def __post_init__(self) -> None:
- sym:10206 rows_to_csv (tallyho/report/csv_export.py:18-23)
  def rows_to_csv(headers: list[str], rows: list[list[object]]) -> str:
- sym:10150 OrderStatus (tallyho/models.py:14-19)
  class OrderStatus(str, Enum):
- sym:10182 Coupon.discount (tallyho/pricing/coupons.py:23-28)
  def discount(self, currency: str = "USD") -> Discount:
- sym:10158 Order (tallyho/models.py:64-109)
  class Order:
- sym:10181 Coupon (tallyho/pricing/coupons.py:15-37)
  class Coupon:
- sym:10154 Customer.__post_init__ (tallyho/models.py:46-47)
  def __post_init__(self) -> None:
- sym:10184 CouponBook (tallyho/pricing/coupons.py:40-63)
  class CouponBook:
- sym:10128 cmd_products (tallyho/cli.py:20-23)
- sym:10187 CouponBook.get (tallyho/pricing/coupons.py:49-50)
- sym:10134 ValidationError (tallyho/errors.py:8-17)
- sym:10234 JsonFileStore._load (tallyho/store/jsonfile.py:25-30)
- sym:10235 JsonFileStore._save (tallyho/store/jsonfile.py:32-37)
- sym:10259 require_positive (tallyho/validate.py:29-31)

---
tokens: 676/800
