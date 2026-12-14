## Task
# relay-order-ids · relay-order-ids · open
Goal: Add a `Repository` method that gives the identifier to hand out for the next purchase.
Workspace: /home/op/bench-work/nb-k/ws/bfp4058-relay-order-ids-av-1/relay-order-ids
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
- rec:4a220b9f decision, open: Tests for `Repository.product` build their inputs with small factory helpers in conftest, not shared module-level objects.
  anchors: tallyho/repository.py:Repository.product
- rec:2395b8db note, open: `Repository` reads files as UTF-8 explicitly; the platform default encoding differs on the Windows build agents.
  anchors: tallyho/repository.py:Repository
- rec:a52aea56 attempt, open: Adding type: ignore comments around `Repository` to quiet the checker…

## Code
- sym:9217 Repository (tallyho/repository.py:32-74)
  class Repository:
- sym:9228 Page (tallyho/store/base.py:10-14)
  class Page:
- sym:9218 Repository.__init__ (tallyho/repository.py:35-36)
- sym:9219 Repository.save_product (tallyho/repository.py:38-39)
- sym:9220 Repository.product (tallyho/repository.py:41-42)
- sym:9222 Repository.save_customer (tallyho/repository.py:48-49)
- sym:9223 Repository.customer (tallyho/repository.py:51-52)
- sym:9224 Repository.save_order (tallyho/repository.py:54-55)
- sym:9131 _repo (tallyho/cli.py:15-17)
- sym:9132 cmd_products (tallyho/cli.py:20-23)
- sym:9133 cmd_export (tallyho/cli.py:26-28)

---
tokens: 694/800
omitted 84 lower-ranked items (expand an id for detail):
- rec:756888f1 decision, open: Order ids are "o" plus a six-digit zero-padded sequence (o000001, o000…
- rec:bf4f56e6 attempt, open: Tried calling `cmd_products` twice to force a refresh; the second call…
- rec:bd2c0172 attempt, open: Adding type: ignore comments around `_repo` to quiet the checker hid a…
- rec:c7a6edcd attempt, open: Adding type: ignore comments around `cmd_export` to quiet the checker…
- rec:53aa5d76 attempt, open: Adding type: ignore comments around `cmd_products` to quiet the checke…
- … and 79 more
