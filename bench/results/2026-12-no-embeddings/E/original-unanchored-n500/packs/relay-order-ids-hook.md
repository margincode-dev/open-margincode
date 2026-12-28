## Task
# relay-order-ids · relay-order-ids · open
Goal: Add `Repository.next_order_id()`, which returns the id to give a new order.
Workspace: /home/op/bench-work/nb-e/ws/bfp59a9-relay-order-ids-av-1/relay-order-ids
Changed (0): nothing yet

## Map
- repo map (35 files):
  .gitignore
  README.md
  pyproject.toml
  tallyho/ (25 files)
  tests/ (7 files)

## Decisions & dead ends
Claims by earlier agents: check against the code; correct wrong ones with `av record --supersedes rec:…`
- rec:5d3dc15b attempt, open: Adding type: ignore comments around `Repository.save_order` to quiet the checker hid a real Optional bug two callers up.
  anchors: tallyho/repository.py:Repository.save_order
- rec:f63d8690 decision, open: `Repository.save_order` keeps its docstring as the one place its behaviour is described; the README only links to it.
  anchors: tallyho/repository.py:Repository.save_order
- rec:45ccf4c6 attempt, open: Replacing the loop in `Repository.save_order` with a comprehension mad…
- rec:e943a262 attempt, open: Wrapping `Repository.save_order` in a bare try/except with a retry loo…

## Code
- sym:5905 Repository.order (tallyho/repository.py:57-59)
- sym:5904 Repository.save_order (tallyho/repository.py:54-55)
- sym:5906 Repository._order_from_record (tallyho/repository.py:61-70)
- sym:5907 Repository.orders (tallyho/repository.py:72-74)
- sym:5897 Repository (tallyho/repository.py:32-74)
  class Repository:
- sym:5908 Page (tallyho/store/base.py:10-14)
  class Page:
- sym:5813 cmd_export (tallyho/cli.py:26-28)
- sym:5880 apply_discounts (tallyho/pricing/discounts.py:46-67)
- sym:5951 Workflow.ship (tallyho/workflow.py:46-47)
- sym:5842 Order (tallyho/models.py:64-109)
- sym:5848 Order.to_dict (tallyho/models.py:98-109)

---
tokens: 710/800
omitted 32 lower-ranked items (expand an id for detail):
- rec:fca9a426 attempt, open: Tried calling `Repository.order` twice to force a refresh; the second…
- rec:d9e01912 attempt, open: Adding type: ignore comments around `Repository._order_from_record` to…
- rec:fe39d279 attempt, open: Replacing the loop in `OrderLine.__post_init__` with a comprehension m…
- rec:2cf42f13 attempt, open: Caching what `Order` returns in a module-level dict broke tests that e…
- rec:143c468c attempt, open: Replacing the loop in `Order.item_count` with a comprehension made it…
- rec:ffeab35e attempt, open: Moving the imports inside `Repository.save_order` to speed up start-up…
- … and 26 more
