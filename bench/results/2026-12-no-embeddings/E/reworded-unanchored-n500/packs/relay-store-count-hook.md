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
  tests/ (7 files)

## Decisions & dead ends
Claims by earlier agents: check against the code; correct wrong ones with `av record --supersedes rec:…`
- rec:7aff5232 decision, open: Constants that `RecordStore.put_many` depends on live at the top of its module in UPPER_CASE, not as magic numbers inline.
  anchors: tallyho/store/base.py:RecordStore.put_many
- rec:f173d6b2 note, open: Remember `RecordStore.put_many` is not thread-safe; each worker needs…
- rec:3a296f33 attempt, open: list_page never returns more than max_page_size (100) records, whateve…
- rec:9156ea26 attempt, open: Caching what `Order.item_count` returns in a module-level dict broke t…

## Code
- sym:13218 RecordStore.put_many (tallyho/store/base.py:39-41)
  def put_many(self, collection: str, records: list[dict]) -> None:
- sym:13225 JsonFileStore.put_many (tallyho/store/jsonfile.py:47-54)
- sym:13219 JsonFileStore (tallyho/store/jsonfile.py:14-72)
  class JsonFileStore(RecordStore):
- sym:13213 RecordStore (tallyho/store/base.py:17-41)
- sym:13229 MemoryStore (tallyho/store/memory.py:12-46)
- sym:13236 count_records (tallyho/store/scan.py:23-24)
- sym:13231 MemoryStore.put (tallyho/store/memory.py:18-26)
- sym:13235 iter_records (tallyho/store/scan.py:10-20)
- sym:13178 Discount.amount_off (tallyho/pricing/discounts.py:22-23)

---
tokens: 701/800
omitted 35 lower-ranked items (expand an id for detail):
- rec:66271dc2 attempt, open: Tried calling `RecordStore.put` twice to force a refresh; the second c…
- rec:3b6ca85d attempt, open: Wrapping `RecordStore` in a bare try/except with a retry loop hid the…
- rec:61b30dc3 attempt, open: Caching what `MemoryStore.list_page` returns in a module-level dict br…
- rec:ddb75c33 attempt, open: Wrapping `RecordStore.delete` in a bare try/except with a retry loop h…
- rec:4a36aac5 attempt, open: Wrapping `count_records` in a bare try/except with a retry loop hid th…
- … and 30 more
