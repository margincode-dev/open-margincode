# tallyho/repository.py

**av: recorded about `tallyho/repository.py`** (by other tasks)
- rec:a63873d1 decision, open: Tests for `Repository.product` build their inputs with small factory helpers in conftest, not shared module-level objects.
  anchors: tallyho/repository.py:Repository.product
- rec:3f4848ea attempt, open: Caching what `Repository.save_customer` returns in a module-level dict broke tests that expect a fresh value per case.
  anchors: tallyho/repository.py:Repository.save_customer
- rec:8224ee1b attempt, open: Caching what `product_to_record` returns in a module-level dict broke tests that expect a fresh value per case.
  anchors: tallyho/repository.py:product_to_record
- rec:35b7f8db decision, open: Order ids are "o" plus a six-digit zero-padded sequence (o000001, o000002, ...): the store lists records in id order, so padded sequence ids keep listings chronological. No UUIDs.
  anchors: tallyho/repository.py:Repository
- rec:8f313355 decision, open: `Repository.save_order` keeps its docstring as the one place its behaviour is described; the README only links to it.
  anchors: tallyho/repository.py:Repository.save_order
- rec:9ffba33c note, open: Deprecation warnings from `Repository.orders` are turned into errors in CI (filterwarnings = error), so fix them when they appear.
  anchors: tallyho/repository.py:Repository.orders
Full text: `av expand <id>`.
Check them against the code; correct wrong ones with `av record --supersedes <id>`.
