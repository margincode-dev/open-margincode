## Task
# relay-order-ids · relay-order-ids · open
Goal: Add a `Repository` method that gives the identifier to hand out for the next purchase.
Workspace: /home/op/bench-work/nb-k/ws/bfp448b-relay-order-ids-av-1/relay-order-ids
Changed (0): nothing yet

## Map
- tallyho/repository.py
- tallyho/cli.py
- tallyho/config.py
  L15: class Config:
  L23: def load_config(path: str | Path) -> Config:
- tallyho/report/csv_export.py
- tallyho/report/table.py
- tallyho/store/jsonfile.py
- tallyho/store/memory.py
- tallyho/text.py
- tests/test_store.py
- repo map (35 files):
  .gitignore
  README.md
  pyproject.toml
  tallyho/ (25 files)
  tests/ (7 files)

## Code
- sym:10877 Repository (tallyho/repository.py:32-74)
  class Repository:
- sym:10888 Page (tallyho/store/base.py:10-14)
  class Page:
- sym:10878 Repository.__init__ (tallyho/repository.py:35-36)
  def __init__(self, store: RecordStore) -> None:
- sym:10879 Repository.save_product (tallyho/repository.py:38-39)
  def save_product(self, p: Product) -> None:
- sym:10880 Repository.product (tallyho/repository.py:41-42)
  def product(self, sku: str) -> Product:
- sym:10882 Repository.save_customer (tallyho/repository.py:48-49)
  def save_customer(self, c: Customer) -> None:
- sym:10883 Repository.customer (tallyho/repository.py:51-52)
  def customer(self, cid: str) -> Customer:
- sym:10884 Repository.save_order (tallyho/repository.py:54-55)
- sym:10791 _repo (tallyho/cli.py:15-17)
- sym:10792 cmd_products (tallyho/cli.py:20-23)
- sym:10793 cmd_export (tallyho/cli.py:26-28)
- sym:10794 main (tallyho/cli.py:31-42)
- sym:10795 Config (tallyho/config.py:15-20)
  class Config:
- sym:10871 orders_to_csv (tallyho/report/csv_export.py:26-32)
- sym:10872 render_table (tallyho/report/table.py:8-19)
- sym:10881 Repository.products (tallyho/repository.py:44-46)
- sym:10887 Repository.orders (tallyho/repository.py:72-74)
- sym:10895 JsonFileStore (tallyho/store/jsonfile.py:14-72)
- sym:10905 MemoryStore (tallyho/store/memory.py:12-46)
- sym:10915 summarize (tallyho/text.py:33-56)
- sym:10952 test_list_page_cursor (tests/test_store.py:20-25)
- sym:10950 store (tests/test_store.py:8-9)

---
tokens: 689/800
