## Task
# relay-order-ids · relay-order-ids · open
Goal: Add `Repository.next_order_id()`, which returns the id to give a new order.
Workspace: /home/op/bench-work/nb-e/ws/bfp50fc-relay-order-ids-av-1/relay-order-ids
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
- rec:00fc5cad attempt, open: Adding type: ignore comments around `Repository.save_order` to quiet the checker hid a real Optional bug two callers up.
  anchors: tallyho/repository.py:Repository.save_order
- rec:a445218a decision, open: `Repository.save_order` keeps its docstring as the one place its behaviour is described; the README only links to it.
  anchors: tallyho/repository.py:Repository.save_order
- rec:6e5a1203 attempt, open: Replacing the loop in `Repository.save_order` with a comprehension mad…
- rec:46bfc6cb attempt, open: Wrapping `Repository.save_order` in a bare try/except with a retry loo…

## Code
- sym:2585 Repository.order (tallyho/repository.py:57-59)
- sym:2584 Repository.save_order (tallyho/repository.py:54-55)
- sym:2586 Repository._order_from_record (tallyho/repository.py:61-70)
- sym:2587 Repository.orders (tallyho/repository.py:72-74)
- sym:2577 Repository (tallyho/repository.py:32-74)
  class Repository:
- sym:2588 Page (tallyho/store/base.py:10-14)
  class Page:
- sym:2493 cmd_export (tallyho/cli.py:26-28)
- sym:2560 apply_discounts (tallyho/pricing/discounts.py:46-67)
- sym:2631 Workflow.ship (tallyho/workflow.py:46-47)
- sym:2522 Order (tallyho/models.py:64-109)
  class Order:
- sym:2528 Order.to_dict (tallyho/models.py:98-109)

---
tokens: 714/800
omitted 32 lower-ranked items (expand an id for detail):
- rec:eb94d4d2 attempt, open: Tried calling `Repository.order` twice to force a refresh; the second…
- rec:acd40532 attempt, open: Adding type: ignore comments around `Repository._order_from_record` to…
- rec:2e25c384 attempt, open: Replacing the loop in `OrderLine.__post_init__` with a comprehension m…
- rec:416dbcd6 attempt, open: Caching what `Order` returns in a module-level dict broke tests that e…
- rec:fe2525e3 attempt, open: Replacing the loop in `Order.item_count` with a comprehension made it…
- rec:86b89030 attempt, open: Moving the imports inside `Repository.save_order` to speed up start-up…
- … and 26 more
