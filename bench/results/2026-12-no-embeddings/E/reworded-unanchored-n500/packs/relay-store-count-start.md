## Task
# relay-store-count · relay-store-count · open
Goal: Give the persistence layer's abstract interface a method that tells how many entries a collection holds (0 for an unknown collection). Every implementation (the in-RAM one and the on-disk one) must support it.
Workspace: /home/op/bench-work/nb-e/ws/bfp6b19-relay-store-count-av-1/relay-store-count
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
- sym:13218 RecordStore.put_many (tallyho/store/base.py:39-41)
  def put_many(self, collection: str, records: list[dict]) -> None:
- sym:13225 JsonFileStore.put_many (tallyho/store/jsonfile.py:47-54)
  def put_many(self, collection: str, records: list[dict]) -> None:
- sym:13219 JsonFileStore (tallyho/store/jsonfile.py:14-72)
  class JsonFileStore(RecordStore):
- sym:13213 RecordStore (tallyho/store/base.py:17-41)
  class RecordStore(ABC):
- sym:13229 MemoryStore (tallyho/store/memory.py:12-46)
  class MemoryStore(RecordStore):
- sym:13236 count_records (tallyho/store/scan.py:23-24)
  def count_records(store: RecordStore, collection: str, where: Callable[[dict], bool] | None = None) -> int:
- sym:13231 MemoryStore.put (tallyho/store/memory.py:18-26)
  def put(self, collection: str, record: dict) -> None:
- sym:13235 iter_records (tallyho/store/scan.py:10-20)
- sym:13178 Discount.amount_off (tallyho/pricing/discounts.py:22-23)
- sym:13121 TallyError (tallyho/errors.py:4-5)
  class TallyError(Exception):
- sym:13234 MemoryStore.list_page (tallyho/store/memory.py:39-46)
- sym:13122 ValidationError (tallyho/errors.py:8-17)
  class ValidationError(TallyError):
- sym:13175 CouponBook.get (tallyho/pricing/coupons.py:49-50)
- sym:13214 RecordStore.put (tallyho/store/base.py:24-25)
- sym:13215 RecordStore.get (tallyho/store/base.py:28-29)
- sym:13271 test_coupon_book_skips_unknown (tests/test_pricing.py:27-31)

---
tokens: 672/800
