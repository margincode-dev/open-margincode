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
- rec:d99bca39 note, open: Remember the `repository` module is not thread-safe; each worker needs its own instance or an external lock.
  anchors: tallyho/repository.py
- rec:58520b66 note, open: Remember `Repository.save_product` is not thread-safe; each worker needs its own instance or an external lock.
  anchors: tallyho/repository.py:Repository.save_product
- rec:1c25a160 attempt, open: Adding type: ignore comments around `Repository` to quiet the checker…
- rec:5b580ba8 note, open: `Repository` reads files as UTF-8 explicitly; the platform default enc…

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
- sym:12610 store (tests/test_store.py:8-9)

---
tokens: 716/800
omitted 95 lower-ranked items (expand an id for detail):
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- rec:7669d2e8 attempt, open: Adding type: ignore comments around `_repo` to quiet the checker hid a…
- rec:7491d3a6 decision, open: New optional parameters of `_repo` are keyword-only (after *), so call…
- rec:86bb07e3 decision, open: The `repository` module keeps its docstring as the one place its behav…
- rec:0bd07020 decision, open: `_repo` keeps its docstring as the one place its behaviour is describe…
- rec:63ec2767 attempt, open: Adding type: ignore comments around `Repository.products` to quiet the…
- … and 89 more
