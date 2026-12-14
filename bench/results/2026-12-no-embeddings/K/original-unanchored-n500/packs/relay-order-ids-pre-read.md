# tallyho/repository.py

**av: recorded about `tallyho/repository.py`** (by other tasks)
- rec:5b974d84 decision, open: Tests for `Repository.product` build their inputs with small factory helpers in conftest, not shared module-level objects.
  anchors: tallyho/repository.py:Repository.product
- rec:b3dfd07b attempt, open: Caching what `Repository.save_customer` returns in a module-level dict broke tests that expect a fresh value per case.
  anchors: tallyho/repository.py:Repository.save_customer
- rec:b65b8fb5 attempt, open: Caching what `product_to_record` returns in a module-level dict broke tests that expect a fresh value per case.
  anchors: tallyho/repository.py:product_to_record
- rec:a8c69818 decision, open: `Repository.save_order` keeps its docstring as the one place its behaviour is described; the README only links to it.
  anchors: tallyho/repository.py:Repository.save_order
- rec:593e8bad note, open: Deprecation warnings from `Repository.orders` are turned into errors in CI (filterwarnings = error), so fix them when they appear.
  anchors: tallyho/repository.py:Repository.orders
- rec:90abdb07 attempt, open: Adding type: ignore comments around `Repository.save_order` to quiet the checker hid a real Optional bug two callers up.
  anchors: tallyho/repository.py:Repository.save_order
- rec:3ba46f7f attempt, open: Adding type: ignore comments around `Repository._order_from_record` to quiet the checker hid a real Optional bug two callers up.
  anchors: tallyho/repository.py:Repository._order_from_record
Full text: `av expand <id>`.
Check them against the code; correct wrong ones with `av record --supersedes <id>`.
