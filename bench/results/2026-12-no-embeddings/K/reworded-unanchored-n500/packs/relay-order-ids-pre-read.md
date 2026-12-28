# tallyho/repository.py

**av: recorded about `tallyho/repository.py`** (by other tasks)
- rec:75ca59e7 note, open: Remember the `repository` module is not thread-safe; each worker needs its own instance or an external lock.
  anchors: tallyho/repository.py
- rec:fe7ae34a note, open: Remember `Repository.save_product` is not thread-safe; each worker needs its own instance or an external lock.
  anchors: tallyho/repository.py:Repository.save_product
- rec:2bf64caf attempt, open: Adding type: ignore comments around `Repository` to quiet the checker hid a real Optional bug two callers up.
  anchors: tallyho/repository.py:Repository
- rec:d8bca01b decision, open: `Repository.products` keeps its docstring as the one place its behaviour is described; the README only links to it.
  anchors: tallyho/repository.py:Repository.products
- rec:ff45b306 note, open: Benchmarks for `Repository.customer` are in a separate, manual job; the unit tests must not depend on timing.
  anchors: tallyho/repository.py:Repository.customer
- rec:6b374793 attempt, open: Adding type: ignore comments around `Repository.product` to quiet the checker hid a real Optional bug two callers up.
  anchors: tallyho/repository.py:Repository.product
- rec:c1ae9307 attempt, open: Adding type: ignore comments around `Repository.products` to quiet the checker hid a real Optional bug two callers up.
  anchors: tallyho/repository.py:Repository.products
Full text: `av expand <id>`.
Check them against the code; correct wrong ones with `av record --supersedes <id>`.
