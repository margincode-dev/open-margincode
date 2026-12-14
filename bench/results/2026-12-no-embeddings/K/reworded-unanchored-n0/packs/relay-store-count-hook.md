## Task
# relay-store-count · relay-store-count · open
Goal: Give the persistence layer's abstract interface a method that tells how many entries a collection holds (0 for an unknown collection). Every implementation (the in-RAM one and the on-disk one) must support it.
Workspace: /home/op/bench-work/nb-k/ws/bfp448b-relay-store-count-av-1/relay-store-count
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
- sym:11558 RecordStore.put_many (tallyho/store/base.py:39-41)
  def put_many(self, collection: str, records: list[dict]) -> None:
- sym:11565 JsonFileStore.put_many (tallyho/store/jsonfile.py:47-54)
  def put_many(self, collection: str, records: list[dict]) -> None:
- sym:11575 iter_records (tallyho/store/scan.py:10-20)
  def iter_records( store: RecordStore, collection: str, where: Callable[[dict], bool] | None = None, page_size: int = 100, ) -> Iterator[dict]:
- sym:11518 Discount.amount_off (tallyho/pricing/discounts.py:22-23)
  def amount_off(self, subtotal: Money) -> Money: # pragma: no cover - abstract
- sym:11553 RecordStore (tallyho/store/base.py:17-41)
  class RecordStore(ABC):
- sym:11461 TallyError (tallyho/errors.py:4-5)
  class TallyError(Exception):
- sym:11559 JsonFileStore (tallyho/store/jsonfile.py:14-72)
  class JsonFileStore(RecordStore):
- sym:11462 ValidationError (tallyho/errors.py:8-17)
  class ValidationError(TallyError):
- sym:11515 CouponBook.get (tallyho/pricing/coupons.py:49-50)
  def get(self, code: str) -> Coupon | None:
- sym:11554 RecordStore.put (tallyho/store/base.py:24-25)
  def put(self, collection: str, record: dict) -> None:
- sym:11555 RecordStore.get (tallyho/store/base.py:28-29)
  def get(self, collection: str, record_id: str) -> dict:
- sym:11611 test_coupon_book_skips_unknown (tests/test_pricing.py:27-31)
  def test_coupon_book_skips_unknown(order):

---
tokens: 657/800
