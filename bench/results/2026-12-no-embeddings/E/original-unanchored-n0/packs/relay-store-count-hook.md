## Task
# relay-store-count · relay-store-count · open
Goal: Add `count(collection)` to the record store: it returns how many records a collection holds (0 for an unknown one). Every backend (MemoryStore and JsonFileStore) must support it.
Workspace: /home/op/bench-work/nb-e/ws/bfp5586-relay-store-count-av-1/relay-store-count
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
- rec:15ff96eb attempt, open: list_page never returns more than max_page_size (100) records, whatever limit asks for, and iter_records/count_records only read its first page. Counting through them stops at 100.
- rec:18333aa3 decision, open: Order ids are "o" plus a six-digit zero-padded sequence (o000001, o000…
- rec:89b09b73 decision, open: Event payloads carry money as integer minor units plus the currency co…

## Code
- sym:4919 JsonFileStore (tallyho/store/jsonfile.py:14-72)
  class JsonFileStore(RecordStore):
- sym:4929 MemoryStore (tallyho/store/memory.py:12-46)
  class MemoryStore(RecordStore):
- sym:4936 count_records (tallyho/store/scan.py:23-24)
- sym:4925 JsonFileStore.put_many (tallyho/store/jsonfile.py:47-54)
- sym:4918 RecordStore.put_many (tallyho/store/base.py:39-41)
- sym:4913 RecordStore (tallyho/store/base.py:17-41)
  class RecordStore(ABC):
- sym:4935 iter_records (tallyho/store/scan.py:10-20)
- sym:4931 MemoryStore.put (tallyho/store/memory.py:18-26)
- sym:4923 JsonFileStore._save (tallyho/store/jsonfile.py:32-37)

---
tokens: 699/800
omitted 24 lower-ranked items (expand an id for detail):
- rec:d42bfbad attempt, open: CouponBook stores codes as code.upper() and get() looks them up with c…
- rec:15098356 attempt, open: Splitting Money by multiplying with 1/n (total.times(Decimal(1) / n))…
- rec:6cdef087 attempt, open: Taxing each line separately (taxes.tax per line) and rounding per line…
- rec:6116dfa3 attempt, open: Currencies have different minor units (JPY 0 decimals, KWD 3). A fixed…
- rec:afbfbff1 decision, open: A refund is booked as the exact reverse of the sale: the same three ac…
- … and 19 more
