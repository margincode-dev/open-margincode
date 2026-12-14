## Task
# relay-store-count · relay-store-count · open
Goal: Give the persistence layer's abstract interface a method that tells how many entries a collection holds (0 for an unknown collection). Every implementation (the in-RAM one and the on-disk one) must support it.
Workspace: /home/op/bench-work/nb-e/ws/bfp6277-relay-store-count-av-1/relay-store-count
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
- rec:0b8b7351 decision, open: Constants that `RecordStore.put_many` depends on live at the top of its module in UPPER_CASE, not as magic numbers inline.
  anchors: tallyho/store/base.py:RecordStore.put_many
- rec:b61ea02f note, open: Remember `RecordStore.put_many` is not thread-safe; each worker needs its own instance or an external lock.
  anchors: tallyho/store/base.py:RecordStore.put_many
- rec:8f926dfb attempt, open: list_page never returns more than max_page_size (100) records, whateve…
- rec:18ac33e3 attempt, open: Caching what `Order.item_count` returns in a module-level dict broke t…

## Code
- sym:9898 RecordStore.put_many (tallyho/store/base.py:39-41)
- sym:9905 JsonFileStore.put_many (tallyho/store/jsonfile.py:47-54)
- sym:9899 JsonFileStore (tallyho/store/jsonfile.py:14-72)
- sym:9893 RecordStore (tallyho/store/base.py:17-41)
  class RecordStore(ABC):
- sym:9909 MemoryStore (tallyho/store/memory.py:12-46)
- sym:9916 count_records (tallyho/store/scan.py:23-24)
- sym:9911 MemoryStore.put (tallyho/store/memory.py:18-26)
- sym:9915 iter_records (tallyho/store/scan.py:10-20)
- sym:9858 Discount.amount_off (tallyho/pricing/discounts.py:22-23)

---
tokens: 707/800
omitted 35 lower-ranked items (expand an id for detail):
- rec:271f77a6 attempt, open: Tried calling `RecordStore.put` twice to force a refresh; the second c…
- rec:01ea0aa7 attempt, open: Wrapping `RecordStore` in a bare try/except with a retry loop hid the…
- rec:16b6d8b3 attempt, open: Caching what `MemoryStore.list_page` returns in a module-level dict br…
- rec:9e03723e attempt, open: Wrapping `RecordStore.delete` in a bare try/except with a retry loop h…
- rec:37b3e3e3 attempt, open: Wrapping `count_records` in a bare try/except with a retry loop hid th…
- … and 30 more
