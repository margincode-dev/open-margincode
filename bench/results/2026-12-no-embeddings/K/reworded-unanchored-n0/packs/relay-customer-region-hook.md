## Task
# relay-customer-region · relay-customer-region · open
Goal: Shopper locations are not checked, so typos such as "us-ca" end up in the database. When a shopper is created, verify its location code and refuse a bad one with the package's validation exception, naming the location attribute.
Workspace: /home/op/bench-work/nb-k/ws/bfp448b-relay-customer-region-av-1/relay-customer-region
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
- sym:10133 TallyError (tallyho/errors.py:4-5)
  class TallyError(Exception):
- sym:10233 JsonFileStore._path (tallyho/store/jsonfile.py:20-23)
  def _path(self, collection: str) -> Path:
- sym:10260 parse_quantity (tallyho/validate.py:34-42)
  def parse_quantity(text: str) -> int:
- sym:10206 rows_to_csv (tallyho/report/csv_export.py:18-23)
  def rows_to_csv(headers: list[str], rows: list[list[object]]) -> str:
- sym:10182 Coupon.discount (tallyho/pricing/coupons.py:23-28)
  def discount(self, currency: str = "USD") -> Discount:
- sym:10181 Coupon (tallyho/pricing/coupons.py:15-37)
  class Coupon:
- sym:10184 CouponBook (tallyho/pricing/coupons.py:40-63)
  class CouponBook:
- sym:10187 CouponBook.get (tallyho/pricing/coupons.py:49-50)
  def get(self, code: str) -> Coupon | None:
- sym:10134 ValidationError (tallyho/errors.py:8-17)
  class ValidationError(TallyError):
- sym:10234 JsonFileStore._load (tallyho/store/jsonfile.py:25-30)
  def _load(self, collection: str) -> dict[str, dict]:
- sym:10235 JsonFileStore._save (tallyho/store/jsonfile.py:32-37)
  def _save(self, collection: str, data: dict[str, dict]) -> None:
- sym:10259 require_positive (tallyho/validate.py:29-31)
  def require_positive(value: int, field: str) -> None:

---
tokens: 632/800
