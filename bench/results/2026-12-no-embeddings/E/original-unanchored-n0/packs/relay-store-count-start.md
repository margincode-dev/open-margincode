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

## Code
- sym:4919 JsonFileStore (tallyho/store/jsonfile.py:14-72)
  class JsonFileStore(RecordStore):
- sym:4929 MemoryStore (tallyho/store/memory.py:12-46)
  class MemoryStore(RecordStore):
- sym:4815 _repo (tallyho/cli.py:15-17)
  def _repo(cfg: Config, dry_run: bool) -> Repository:
- sym:4913 RecordStore (tallyho/store/base.py:17-41)
  class RecordStore(ABC):
- sym:4819 Config (tallyho/config.py:15-20)
  class Config:
- sym:4936 count_records (tallyho/store/scan.py:23-24)
- sym:4935 iter_records (tallyho/store/scan.py:10-20)
- sym:4828 EventBus (tallyho/events.py:11-22)
  class EventBus:
- sym:4925 JsonFileStore.put_many (tallyho/store/jsonfile.py:47-54)
- sym:4832 Entry (tallyho/ledger.py:15-20)
  class Entry:
- sym:4826 NotFound (tallyho/errors.py:24-25)
- sym:4835 Ledger.record_sale (tallyho/ledger.py:37-44)
- sym:4833 Ledger (tallyho/ledger.py:24-53)
  class Ledger:
- sym:4918 RecordStore.put_many (tallyho/store/base.py:39-41)
- sym:4846 Order (tallyho/models.py:64-109)

---
tokens: 705/800
omitted 14 lower-ranked items (expand an id for detail):
- sym:4974 store (tests/test_store.py:8-9)
- sym:4818 main (tallyho/cli.py:31-42)
- sym:4901 Repository (tallyho/repository.py:32-74)
- sym:4902 Repository.__init__ (tallyho/repository.py:35-36)
- sym:4903 Repository.save_product (tallyho/repository.py:38-39)
- sym:4904 Repository.product (tallyho/repository.py:41-42)
- sym:4905 Repository.products (tallyho/repository.py:44-46)
- sym:4906 Repository.save_customer (tallyho/repository.py:48-49)
- sym:4907 Repository.customer (tallyho/repository.py:51-52)
- … and 5 more
