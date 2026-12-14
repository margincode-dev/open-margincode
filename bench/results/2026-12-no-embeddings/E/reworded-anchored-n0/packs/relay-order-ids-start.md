## Task
# relay-order-ids · relay-order-ids · open
Goal: Add a `Repository` method that gives the identifier to hand out for the next purchase.
Workspace: /home/op/bench-work/nb-e/ws/bfp5e2c-relay-order-ids-av-1/relay-order-ids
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
- rec:1731eee0 decision, open: Order ids are "o" plus a six-digit zero-padded sequence (o000001, o000002, ...): the store lists records in id order, so padded sequence ids keep listings chronological. No UUIDs.
  anchors: tallyho/repository.py:Repository
  The sequence is the number of orders stored so far plus one.

## Code
- sym:7471 _repo (tallyho/cli.py:15-17)
  def _repo(cfg: Config, dry_run: bool) -> Repository:
- sym:7473 cmd_export (tallyho/cli.py:26-28)
  def cmd_export(repo: Repository, args: argparse.Namespace) -> int:
- sym:7557 Repository (tallyho/repository.py:32-74)
  class Repository:
- sym:7475 Config (tallyho/config.py:15-20)
  class Config:
- sym:7499 OrderLine (tallyho/models.py:51-60)
  class OrderLine:
- sym:7568 Page (tallyho/store/base.py:10-14)
  class Page:
- sym:7491 Ledger.record_sale (tallyho/ledger.py:37-44)
- sym:7558 Repository.__init__ (tallyho/repository.py:35-36)
- sym:7500 OrderLine.__post_init__ (tallyho/models.py:55-56)
- sym:7559 Repository.save_product (tallyho/repository.py:38-39)
- sym:7502 Order (tallyho/models.py:64-109)
- sym:7560 Repository.product (tallyho/repository.py:41-42)

---
tokens: 709/800
omitted 16 lower-ranked items (expand an id for detail):
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- sym:7562 Repository.save_customer (tallyho/repository.py:48-49)
- sym:7563 Repository.customer (tallyho/repository.py:51-52)
- sym:7498 Customer.__post_init__ (tallyho/models.py:46-47)
- sym:7564 Repository.save_order (tallyho/repository.py:54-55)
- sym:7472 cmd_products (tallyho/cli.py:20-23)
- sym:7474 main (tallyho/cli.py:31-42)
- sym:7551 orders_to_csv (tallyho/report/csv_export.py:26-32)
- … and 8 more
