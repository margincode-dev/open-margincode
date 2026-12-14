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
- rec:424cfb4e decision, open: Order ids are "o" plus a six-digit zero-padded sequence (o000001, o000002, ...): the store lists records in id order, so padded sequence ids keep listings chronological. No UUIDs.
  anchors: tallyho/repository.py:Repository
  The sequence is the number of orders stored so far plus one.

## Code
- sym:1599 JsonFileStore (tallyho/store/jsonfile.py:14-72)
  class JsonFileStore(RecordStore):
- sym:1609 MemoryStore (tallyho/store/memory.py:12-46)
  class MemoryStore(RecordStore):
- sym:1495 _repo (tallyho/cli.py:15-17)
  def _repo(cfg: Config, dry_run: bool) -> Repository:
- sym:1593 RecordStore (tallyho/store/base.py:17-41)
  class RecordStore(ABC):
- sym:1499 Config (tallyho/config.py:15-20)
  class Config:
- sym:1616 count_records (tallyho/store/scan.py:23-24)
- sym:1615 iter_records (tallyho/store/scan.py:10-20)
- sym:1508 EventBus (tallyho/events.py:11-22)
  class EventBus:
- sym:1605 JsonFileStore.put_many (tallyho/store/jsonfile.py:47-54)
- sym:1512 Entry (tallyho/ledger.py:15-20)

---
tokens: 718/800
omitted 19 lower-ranked items (expand an id for detail):
- sym:1506 NotFound (tallyho/errors.py:24-25)
- sym:1515 Ledger.record_sale (tallyho/ledger.py:37-44)
- sym:1513 Ledger (tallyho/ledger.py:24-53)
- sym:1598 RecordStore.put_many (tallyho/store/base.py:39-41)
- sym:1526 Order (tallyho/models.py:64-109)
- sym:1654 store (tests/test_store.py:8-9)
- sym:1498 main (tallyho/cli.py:31-42)
- sym:1581 Repository (tallyho/repository.py:32-74)
- sym:1582 Repository.__init__ (tallyho/repository.py:35-36)
- … and 10 more
