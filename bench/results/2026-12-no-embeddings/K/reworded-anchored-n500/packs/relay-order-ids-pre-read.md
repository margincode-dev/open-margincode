# tallyho/repository.py

**av: recorded about `tallyho/repository.py`** (by other tasks)
- rec:d6a01ab7 note, open: Remember the `repository` module is not thread-safe; each worker needs its own instance or an external lock.
  anchors: tallyho/repository.py
- rec:1d7ce2c5 note, open: Remember `Repository.save_product` is not thread-safe; each worker needs its own instance or an external lock.
  anchors: tallyho/repository.py:Repository.save_product
- rec:a52aea56 attempt, open: Adding type: ignore comments around `Repository` to quiet the checker hid a real Optional bug two callers up.
  anchors: tallyho/repository.py:Repository
- rec:fa2d426b decision, open: `Repository.products` keeps its docstring as the one place its behaviour is described; the README only links to it.
  anchors: tallyho/repository.py:Repository.products
- rec:1f2280c7 note, open: Benchmarks for `Repository.customer` are in a separate, manual job; the unit tests must not depend on timing.
  anchors: tallyho/repository.py:Repository.customer
- rec:78d41038 attempt, open: Adding type: ignore comments around `Repository.product` to quiet the checker hid a real Optional bug two callers up.
  anchors: tallyho/repository.py:Repository.product
- rec:a01434f3 attempt, open: Adding type: ignore comments around `Repository.products` to quiet the checker hid a real Optional bug two callers up.
  anchors: tallyho/repository.py:Repository.products
Full text: `av expand <id>`.
Check them against the code; correct wrong ones with `av record --supersedes <id>`.
