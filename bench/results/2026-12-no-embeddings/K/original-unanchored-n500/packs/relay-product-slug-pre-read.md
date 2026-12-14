# tallyho/models.py

**av: recorded about `tallyho/models.py`** (by other tasks)
- rec:83516187 note, open: Remember the `models` module is not thread-safe; each worker needs its own instance or an external lock.
  anchors: tallyho/models.py
- rec:20313ecb note, open: Remember `OrderStatus` is not thread-safe; each worker needs its own instance or an external lock.
  anchors: tallyho/models.py:OrderStatus
- rec:5661fc03 note, open: `Order.subtotal` reads files as UTF-8 explicitly; the platform default encoding differs on the Windows build agents.
  anchors: tallyho/models.py:Order.subtotal
- rec:01a92194 note, open: `Order.to_dict` reads files as UTF-8 explicitly; the platform default encoding differs on the Windows build agents.
  anchors: tallyho/models.py:Order.to_dict
- rec:c7d044f8 decision, open: Tests for `Product` build their inputs with small factory helpers in conftest, not shared module-level objects.
  anchors: tallyho/models.py:Product
- rec:63a39a2d note, open: `Product.__post_init__` is on the hot path of the nightly batch job; profile before adding work to it.
  anchors: tallyho/models.py:Product.__post_init__
- rec:c4dfd9fa decision, open: Constants that `Product` depends on live at the top of its module in UPPER_CASE, not as magic numbers inline.
  anchors: tallyho/models.py:Product
Full text: `av expand <id>`.
Check them against the code; correct wrong ones with `av record --supersedes <id>`.
