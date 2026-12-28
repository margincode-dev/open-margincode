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
- rec:b352eb81 note, open: Remember the `repository` module is not thread-safe; each worker needs its own instance or an external lock.
  anchors: tallyho/repository.py
- rec:c5c3e697 note, open: Remember `Repository.save_product` is not thread-safe; each worker needs its own instance or an external lock.
  anchors: tallyho/repository.py:Repository.save_product
- rec:d6929521 attempt, open: Adding type: ignore comments around `Repository` to quiet the checker…

## Code
- sym:9217 Repository (tallyho/repository.py:32-74)
  class Repository:
- sym:9219 Repository.save_product (tallyho/repository.py:38-39)
  def save_product(self, p: Product) -> None:
- sym:9222 Repository.save_customer (tallyho/repository.py:48-49)
- sym:9224 Repository.save_order (tallyho/repository.py:54-55)
- sym:9223 Repository.customer (tallyho/repository.py:51-52)
- sym:9226 Repository._order_from_record (tallyho/repository.py:61-70)
- sym:9228 Page (tallyho/store/base.py:10-14)
- sym:9218 Repository.__init__ (tallyho/repository.py:35-36)
- sym:9220 Repository.product (tallyho/repository.py:41-42)
- sym:9214 product_from_record (tallyho/repository.py:19-21)
- sym:9225 Repository.order (tallyho/repository.py:57-59)

---
tokens: 703/800
omitted 96 lower-ranked items (expand an id for detail):
- rec:0278555d decision, open: Order ids are "o" plus a six-digit zero-padded sequence (o000001, o000…
- rec:7808ec93 note, open: `Repository` reads files as UTF-8 explicitly; the platform default enc…
- rec:5402c3a1 attempt, open: Adding type: ignore comments around `_repo` to quiet the checker hid a…
- rec:1cc96cf6 decision, open: New optional parameters of `_repo` are keyword-only (after *), so call…
- rec:543a86f1 decision, open: The `repository` module keeps its docstring as the one place its behav…
- … and 91 more
