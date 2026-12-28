## Task
# relay-store-count · relay-store-count · open
Goal: Add `count(collection)` to the record store: it returns how many records a collection holds (0 for an unknown one). Every backend (MemoryStore and JsonFileStore) must support it.
Workspace: /home/op/bench-work/nb-e/ws/bfp4ccd-relay-store-count-av-1/relay-store-count
Changed (0): nothing yet

## Map
- tallyho/store/jsonfile.py
- tallyho/store/memory.py
- tallyho/cli.py
- tallyho/store/base.py
- tests/test_store.py
- tallyho/config.py
- tallyho/repository.py
- tallyho/store/scan.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)

## Decisions & dead ends
Claims by earlier agents: check against the code; correct wrong ones with `av record --supersedes rec:…`
- rec:d255ab75 attempt, open: list_page never returns more than max_page_size (100) records, whatever limit asks for, and iter_records/count_records only read its first page. Counting through them stops at 100.
  anchors: tallyho/store/base.py:RecordStore.list_page
- rec:424cfb4e decision, open: Order ids are "o" plus a six-digit zero-padded sequence (o000001, o000…
- rec:023f966a decision, open: Errors about customer data must not echo the rejected value: they are…

## Code
- sym:1599 JsonFileStore (tallyho/store/jsonfile.py:14-72)
- sym:1609 MemoryStore (tallyho/store/memory.py:12-46)
  class MemoryStore(RecordStore):
- sym:1616 count_records (tallyho/store/scan.py:23-24)
- sym:1605 JsonFileStore.put_many (tallyho/store/jsonfile.py:47-54)
- sym:1598 RecordStore.put_many (tallyho/store/base.py:39-41)
- sym:1593 RecordStore (tallyho/store/base.py:17-41)
  class RecordStore(ABC):
- sym:1615 iter_records (tallyho/store/scan.py:10-20)
- sym:1611 MemoryStore.put (tallyho/store/memory.py:18-26)
- sym:1603 JsonFileStore._save (tallyho/store/jsonfile.py:32-37)

---
tokens: 709/800
omitted 24 lower-ranked items (expand an id for detail):
- rec:63a97d9a attempt, open: CouponBook stores codes as code.upper() and get() looks them up with c…
- rec:2a422e19 attempt, open: Splitting Money by multiplying with 1/n (total.times(Decimal(1) / n))…
- rec:629b363b attempt, open: Taxing each line separately (taxes.tax per line) and rounding per line…
- rec:9f9ea2b5 attempt, open: Currencies have different minor units (JPY 0 decimals, KWD 3). A fixed…
- rec:f47d3f4f decision, open: Event payloads carry money as integer minor units plus the currency co…
- … and 19 more
