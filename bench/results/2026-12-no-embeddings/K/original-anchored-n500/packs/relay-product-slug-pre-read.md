# tallyho/models.py

**av: recorded about `tallyho/models.py`** (by other tasks)
- rec:40bbab4c decision, open: Product slugs are the slugified SKU and name together: MUG-1 "Blue mug" -> "mug-1-blue-mug". Names alone collide (two SKUs called "Blue mug"), so the SKU always leads.
  anchors: tallyho/models.py:Product
- rec:e82c2b37 note, open: Remember the `models` module is not thread-safe; each worker needs its own instance or an external lock.
  anchors: tallyho/models.py
- rec:3048326d note, open: Remember `OrderStatus` is not thread-safe; each worker needs its own instance or an external lock.
  anchors: tallyho/models.py:OrderStatus
- rec:4d2d3967 note, open: `Order.subtotal` reads files as UTF-8 explicitly; the platform default encoding differs on the Windows build agents.
  anchors: tallyho/models.py:Order.subtotal
- rec:9103aad9 note, open: `Order.to_dict` reads files as UTF-8 explicitly; the platform default encoding differs on the Windows build agents.
  anchors: tallyho/models.py:Order.to_dict
- rec:d43a9665 decision, open: Tests for `Product` build their inputs with small factory helpers in conftest, not shared module-level objects.
  anchors: tallyho/models.py:Product
- rec:4cc54da4 note, open: `Product.__post_init__` is on the hot path of the nightly batch job; profile before adding work to it.
  anchors: tallyho/models.py:Product.__post_init__
Full text: `av expand <id>`.
Check them against the code; correct wrong ones with `av record --supersedes <id>`.
