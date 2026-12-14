## Task
# relay-store-count · relay-store-count · open
Goal: Add `count(collection)` to the record store: it returns how many records a collection holds (0 for an unknown one). Every backend (MemoryStore and JsonFileStore) must support it.
Workspace: /home/op/bench-work/nb-k/ws/bfp3409-relay-store-count-av-1/relay-store-count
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
- sym:4913 RecordStore (tallyho/store/base.py:17-41)
  class RecordStore(ABC):
- sym:4936 count_records (tallyho/store/scan.py:23-24)
  def count_records(store: RecordStore, collection: str, where: Callable[[dict], bool] | None = None) -> int:
- sym:4935 iter_records (tallyho/store/scan.py:10-20)
- sym:4925 JsonFileStore.put_many (tallyho/store/jsonfile.py:47-54)
- sym:4918 RecordStore.put_many (tallyho/store/base.py:39-41)
- sym:4815 _repo (tallyho/cli.py:15-17)
- sym:4974 store (tests/test_store.py:8-9)
- sym:4818 main (tallyho/cli.py:31-42)
- sym:4819 Config (tallyho/config.py:15-20)
- sym:4901 Repository (tallyho/repository.py:32-74)
- sym:4902 Repository.__init__ (tallyho/repository.py:35-36)
- sym:4903 Repository.save_product (tallyho/repository.py:38-39)
- sym:4904 Repository.product (tallyho/repository.py:41-42)

---
tokens: 681/800
omitted 8 lower-ranked items (expand an id for detail):
- sym:4905 Repository.products (tallyho/repository.py:44-46)
- sym:4906 Repository.save_customer (tallyho/repository.py:48-49)
- sym:4907 Repository.customer (tallyho/repository.py:51-52)
- sym:4908 Repository.save_order (tallyho/repository.py:54-55)
- sym:4909 Repository.order (tallyho/repository.py:57-59)
- sym:4911 Repository.orders (tallyho/repository.py:72-74)
- sym:4975 test_put_get_delete (tests/test_store.py:12-17)
- sym:4976 test_list_page_cursor (tests/test_store.py:20-25)
