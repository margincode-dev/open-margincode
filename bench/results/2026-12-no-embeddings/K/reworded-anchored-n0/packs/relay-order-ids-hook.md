## Task
# relay-order-ids · relay-order-ids · open
Goal: Add a `Repository` method that gives the identifier to hand out for the next purchase.
Workspace: /home/op/bench-work/nb-k/ws/bfp3c4a-relay-order-ids-av-1/relay-order-ids
Changed (0): nothing yet

## Map
- tallyho/repository.py
- tallyho/cli.py
- tallyho/config.py
- tallyho/report/csv_export.py
- tallyho/report/table.py
- tallyho/store/jsonfile.py
- tallyho/store/memory.py
- tallyho/text.py
- tests/test_store.py

## Decisions & dead ends
Claims by earlier agents: check against the code; correct wrong ones with `av record --supersedes rec:…`
- rec:2d9d8989 decision, open: Order ids are "o" plus a six-digit zero-padded sequence (o000001, o000002, ...): the store lists records in id order, so padded sequence ids keep listings chronological. No UUIDs.
  anchors: tallyho/repository.py:Repository
  The sequence is the number of orders stored so far plus one.

## Code
- sym:7557 Repository (tallyho/repository.py:32-74)
  class Repository:
- sym:7568 Page (tallyho/store/base.py:10-14)
  class Page:
- sym:7558 Repository.__init__ (tallyho/repository.py:35-36)
  def __init__(self, store: RecordStore) -> None:
- sym:7559 Repository.save_product (tallyho/repository.py:38-39)
  def save_product(self, p: Product) -> None:
- sym:7560 Repository.product (tallyho/repository.py:41-42)
  def product(self, sku: str) -> Product:
- sym:7562 Repository.save_customer (tallyho/repository.py:48-49)
- sym:7563 Repository.customer (tallyho/repository.py:51-52)
- sym:7564 Repository.save_order (tallyho/repository.py:54-55)
- sym:7471 _repo (tallyho/cli.py:15-17)
- sym:7472 cmd_products (tallyho/cli.py:20-23)
- sym:7473 cmd_export (tallyho/cli.py:26-28)
- sym:7474 main (tallyho/cli.py:31-42)

---
tokens: 707/800
omitted 11 lower-ranked items (expand an id for detail):
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- sym:7475 Config (tallyho/config.py:15-20)
- sym:7551 orders_to_csv (tallyho/report/csv_export.py:26-32)
- sym:7552 render_table (tallyho/report/table.py:8-19)
- sym:7561 Repository.products (tallyho/repository.py:44-46)
- sym:7567 Repository.orders (tallyho/repository.py:72-74)
- sym:7575 JsonFileStore (tallyho/store/jsonfile.py:14-72)
- sym:7585 MemoryStore (tallyho/store/memory.py:12-46)
- … and 3 more
