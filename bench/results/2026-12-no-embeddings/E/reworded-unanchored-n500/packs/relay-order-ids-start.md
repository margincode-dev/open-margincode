## Task
# relay-order-ids · relay-order-ids · open
Goal: Add a `Repository` method that gives the identifier to hand out for the next purchase.
Workspace: /home/op/bench-work/nb-e/ws/bfp6b19-relay-order-ids-av-1/relay-order-ids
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
- rec:6b15ed07 decision, open: Tests for `Repository.product` build their inputs with small factory helpers in conftest, not shared module-level objects.
  anchors: tallyho/repository.py:Repository.product
- rec:5b580ba8 note, open: `Repository` reads files as UTF-8 explicitly; the platform default encoding differs on the Windows build agents.
  anchors: tallyho/repository.py:Repository
- rec:1c25a160 attempt, open: Adding type: ignore comments around `Repository` to quiet the checker…
- rec:94810159 attempt, open: Tried calling `cmd_products` twice to force a refresh; the second call…

## Code
- sym:12537 Repository (tallyho/repository.py:32-74)
  class Repository:
- sym:12539 Repository.save_product (tallyho/repository.py:38-39)
- sym:12542 Repository.save_customer (tallyho/repository.py:48-49)
- sym:12544 Repository.save_order (tallyho/repository.py:54-55)
- sym:12543 Repository.customer (tallyho/repository.py:51-52)
- sym:12546 Repository._order_from_record (tallyho/repository.py:61-70)
- sym:12548 Page (tallyho/store/base.py:10-14)
  class Page:
- sym:12538 Repository.__init__ (tallyho/repository.py:35-36)
- sym:12540 Repository.product (tallyho/repository.py:41-42)
- sym:12534 product_from_record (tallyho/repository.py:19-21)
- sym:12454 main (tallyho/cli.py:31-42)

---
tokens: 695/800
omitted 86 lower-ranked items (expand an id for detail):
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- rec:7669d2e8 attempt, open: Adding type: ignore comments around `_repo` to quiet the checker hid a…
- rec:25268ba1 attempt, open: Adding type: ignore comments around `cmd_export` to quiet the checker…
- rec:8f129fe1 attempt, open: Adding type: ignore comments around `cmd_products` to quiet the checke…
- rec:420d4d5b attempt, open: Wrapping `cmd_products` in a bare try/except with a retry loop hid the…
- … and 81 more
