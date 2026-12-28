# tallyho/repository.py

**av: recorded about `tallyho/repository.py`** (by other tasks)
- rec:d6929521 attempt, open: Adding type: ignore comments around `Repository` to quiet the checker hid a real Optional bug two callers up.
  anchors: tallyho/repository.py:Repository
- rec:e13f29d8 decision, open: Tests for `Repository.product` build their inputs with small factory helpers in conftest, not shared module-level objects.
  anchors: tallyho/repository.py:Repository.product
- rec:9633ba24 decision, open: `Repository.save_order` keeps its docstring as the one place its behaviour is described; the README only links to it.
  anchors: tallyho/repository.py:Repository.save_order
- rec:e8f4988b decision, open: `Repository.products` keeps its docstring as the one place its behaviour is described; the README only links to it.
  anchors: tallyho/repository.py:Repository.products
- rec:b2042174 decision, open: New optional parameters of `Repository.products` are keyword-only (after *), so call sites stay readable when options are added.
  anchors: tallyho/repository.py:Repository.products
- rec:1d53e6ab attempt, open: Adding type: ignore comments around `Repository.products` to quiet the checker hid a real Optional bug two callers up.
  anchors: tallyho/repository.py:Repository.products
- rec:b25749ce attempt, open: Adding type: ignore comments around `Repository.save_order` to quiet the checker hid a real Optional bug two callers up.
  anchors: tallyho/repository.py:Repository.save_order
Full text: `av expand <id>`.
Check them against the code; correct wrong ones with `av record --supersedes <id>`.
