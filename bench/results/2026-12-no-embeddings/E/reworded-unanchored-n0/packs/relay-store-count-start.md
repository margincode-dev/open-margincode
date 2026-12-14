## Task
# relay-store-count · relay-store-count · open
Goal: Give the persistence layer's abstract interface a method that tells how many entries a collection holds (0 for an unknown collection). Every implementation (the in-RAM one and the on-disk one) must support it.
Workspace: /home/op/bench-work/nb-e/ws/bfp66f5-relay-store-count-av-1/relay-store-count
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
- sym:11472 Entry (tallyho/ledger.py:15-20)
  class Entry:
- sym:11558 RecordStore.put_many (tallyho/store/base.py:39-41)
  def put_many(self, collection: str, records: list[dict]) -> None:
- sym:11476 Ledger.balances (tallyho/ledger.py:46-50)
  def balances(self) -> dict[str, Money]:
- sym:11565 JsonFileStore.put_many (tallyho/store/jsonfile.py:47-54)
  def put_many(self, collection: str, records: list[dict]) -> None:
- sym:11455 _repo (tallyho/cli.py:15-17)
- sym:11575 iter_records (tallyho/store/scan.py:10-20)
- sym:11468 EventBus (tallyho/events.py:11-22)
  class EventBus:
- sym:11518 Discount.amount_off (tallyho/pricing/discounts.py:22-23)
- sym:11466 NotFound (tallyho/errors.py:24-25)
  class NotFound(TallyError):
- sym:11553 RecordStore (tallyho/store/base.py:17-41)
- sym:11461 TallyError (tallyho/errors.py:4-5)
- sym:11473 Ledger (tallyho/ledger.py:24-53)
- sym:11459 Config (tallyho/config.py:15-20)
- sym:11559 JsonFileStore (tallyho/store/jsonfile.py:14-72)
- sym:11486 Order (tallyho/models.py:64-109)
- sym:11462 ValidationError (tallyho/errors.py:8-17)
- sym:11515 CouponBook.get (tallyho/pricing/coupons.py:49-50)
- sym:11554 RecordStore.put (tallyho/store/base.py:24-25)
- sym:11555 RecordStore.get (tallyho/store/base.py:28-29)
- sym:11611 test_coupon_book_skips_unknown (tests/test_pricing.py:27-31)

---
tokens: 678/800
