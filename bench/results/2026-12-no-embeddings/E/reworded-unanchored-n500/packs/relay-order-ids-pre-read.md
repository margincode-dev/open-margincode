# tallyho/repository.py

**av: recorded about `tallyho/repository.py`** (by other tasks)
- rec:1c25a160 attempt, open: Adding type: ignore comments around `Repository` to quiet the checker hid a real Optional bug two callers up.
  anchors: tallyho/repository.py:Repository
- rec:6b15ed07 decision, open: Tests for `Repository.product` build their inputs with small factory helpers in conftest, not shared module-level objects.
  anchors: tallyho/repository.py:Repository.product
- rec:d575dce4 decision, open: `Repository.save_order` keeps its docstring as the one place its behaviour is described; the README only links to it.
  anchors: tallyho/repository.py:Repository.save_order
- rec:8f009ba7 decision, open: `Repository.products` keeps its docstring as the one place its behaviour is described; the README only links to it.
  anchors: tallyho/repository.py:Repository.products
- rec:6cd34675 decision, open: New optional parameters of `Repository.products` are keyword-only (after *), so call sites stay readable when options are added.
  anchors: tallyho/repository.py:Repository.products
- rec:63ec2767 attempt, open: Adding type: ignore comments around `Repository.products` to quiet the checker hid a real Optional bug two callers up.
  anchors: tallyho/repository.py:Repository.products
- rec:64ecf9b8 attempt, open: Adding type: ignore comments around `Repository.save_order` to quiet the checker hid a real Optional bug two callers up.
  anchors: tallyho/repository.py:Repository.save_order
Full text: `av expand <id>`.
Check them against the code; correct wrong ones with `av record --supersedes <id>`.
