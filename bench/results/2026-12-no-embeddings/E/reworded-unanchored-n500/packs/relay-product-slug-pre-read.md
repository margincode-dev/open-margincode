# tallyho/models.py

**av: recorded about `tallyho/models.py`** (by other tasks)
- rec:fba32c8a attempt, open: Caching what `Order.item_count` returns in a module-level dict broke tests that expect a fresh value per case.
  anchors: tallyho/models.py:Order.item_count
- rec:cc44c88c decision, open: Constants that `Product` depends on live at the top of its module in UPPER_CASE, not as magic numbers inline.
  anchors: tallyho/models.py:Product
- rec:fe649cb2 attempt, open: Caching what `Product.__post_init__` returns in a module-level dict broke tests that expect a fresh value per case.
  anchors: tallyho/models.py:Product.__post_init__
- rec:966d2fc3 note, open: Remember the `models` module is not thread-safe; each worker needs its own instance or an external lock.
  anchors: tallyho/models.py
- rec:1f952763 note, open: Remember `OrderStatus` is not thread-safe; each worker needs its own instance or an external lock.
  anchors: tallyho/models.py:OrderStatus
- rec:0ab65186 note, open: `Order.subtotal` reads files as UTF-8 explicitly; the platform default encoding differs on the Windows build agents.
  anchors: tallyho/models.py:Order.subtotal
- rec:51f38923 decision, open: Constants that the `models` module depends on live at the top of its module in UPPER_CASE, not as magic numbers inline.
  anchors: tallyho/models.py
Full text: `av expand <id>`.
Check them against the code; correct wrong ones with `av record --supersedes <id>`.
