## Task
# relay-order-ids · relay-order-ids · open
Goal: Add a `Repository` method that gives the identifier to hand out for the next purchase.
Workspace: /home/op/bench-work/nb-e/ws/bfp6277-relay-order-ids-av-1/relay-order-ids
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
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)

## Decisions & dead ends
Claims by earlier agents: check against the code; correct wrong ones with `av record --supersedes rec:…`
- rec:e13f29d8 decision, open: Tests for `Repository.product` build their inputs with small factory helpers in conftest, not shared module-level objects.
  anchors: tallyho/repository.py:Repository.product
- rec:7808ec93 note, open: `Repository` reads files as UTF-8 explicitly; the platform default encoding differs on the Windows build agents.
  anchors: tallyho/repository.py:Repository
- rec:d6929521 attempt, open: Adding type: ignore comments around `Repository` to quiet the checker…

## Code
- sym:9217 Repository (tallyho/repository.py:32-74)
  class Repository:
- sym:9219 Repository.save_product (tallyho/repository.py:38-39)
- sym:9222 Repository.save_customer (tallyho/repository.py:48-49)
- sym:9224 Repository.save_order (tallyho/repository.py:54-55)
- sym:9223 Repository.customer (tallyho/repository.py:51-52)
  def customer(self, cid: str) -> Customer:
- sym:9226 Repository._order_from_record (tallyho/repository.py:61-70)
- sym:9228 Page (tallyho/store/base.py:10-14)
- sym:9218 Repository.__init__ (tallyho/repository.py:35-36)
- sym:9220 Repository.product (tallyho/repository.py:41-42)
- sym:9214 product_from_record (tallyho/repository.py:19-21)
- sym:9225 Repository.order (tallyho/repository.py:57-59)

---
tokens: 701/800
omitted 87 lower-ranked items (expand an id for detail):
- rec:0278555d decision, open: Order ids are "o" plus a six-digit zero-padded sequence (o000001, o000…
- rec:692ed736 attempt, open: Tried calling `cmd_products` twice to force a refresh; the second call…
- rec:5402c3a1 attempt, open: Adding type: ignore comments around `_repo` to quiet the checker hid a…
- rec:99b21d60 attempt, open: Adding type: ignore comments around `cmd_export` to quiet the checker…
- rec:806d36af attempt, open: Adding type: ignore comments around `cmd_products` to quiet the checke…
- … and 82 more
