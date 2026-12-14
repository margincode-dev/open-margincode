# tallyho/models.py

**av: recorded about `tallyho/models.py`** (by other tasks)
- rec:6fc2ee5d attempt, open: Adding type: ignore comments around `OrderStatus` to quiet the checker hid a real Optional bug two callers up.
  anchors: tallyho/models.py:OrderStatus
- rec:77395c6b decision, open: Log lines from `Customer` go through the logging module, never print(), so operators can filter them by logger name.
  anchors: tallyho/models.py:Customer
- rec:2ab4e62e decision, open: Log lines from `Order.remove` go through the logging module, never print(), so operators can filter them by logger name.
  anchors: tallyho/models.py:Order.remove
- rec:9eea9dce note, open: Deprecation warnings from `Customer` are turned into errors in CI (filterwarnings = error), so fix them when they appear.
  anchors: tallyho/models.py:Customer
- rec:b074ebe6 attempt, open: Moving the imports inside `Product.__post_init__` to speed up start-up saved under a millisecond and confused the linter.
  anchors: tallyho/models.py:Product.__post_init__
- rec:6dd3f807 decision, open: Log lines from the `models` module go through the logging module, never print(), so operators can filter them by logger name.
  anchors: tallyho/models.py
- rec:b121ba9d decision, open: Log lines from `OrderLine.subtotal` go through the logging module, never print(), so operators can filter them by logger name.
  anchors: tallyho/models.py:OrderLine.subtotal
Full text: `av expand <id>`.
Check them against the code; correct wrong ones with `av record --supersedes <id>`.
# tallyho/validate.py

**av: recorded about `tallyho/validate.py`** (by other tasks)
- rec:b37d7814 decision, open: Errors about customer data must not echo the rejected value: they are logged and sent to support. Say what is wrong ("invalid region"), set field=, never include the value.
  anchors: tallyho/validate.py:check_region
- rec:f9bccd9e attempt, open: Adding type: ignore comments around the `validate` module to quiet the checker hid a real Optional bug two callers up.
  anchors: tallyho/validate.py
- rec:25e25cfd attempt, open: Tried calling `check_sku` twice to force a refresh; the second call returned the same stale object and nothing updated.
  anchors: tallyho/validate.py:check_sku
- rec:171859cf attempt, open: Caching what `check_sku` returns in a module-level dict broke tests that expect a fresh value per case.
  anchors: tallyho/validate.py:check_sku
- rec:35d42d06 decision, open: Tests for `check_sku` build their inputs with small factory helpers in conftest, not shared module-level objects.
  anchors: tallyho/validate.py:check_sku
- rec:153b8bbe attempt, open: Adding type: ignore comments around `check_email` to quiet the checker hid a real Optional bug two callers up.
  anchors: tallyho/validate.py:check_email
- rec:8a9471b4 attempt, open: Tried calling `check_email` twice to force a refresh; the second call returned the same stale object and nothing updated.
  anchors: tallyho/validate.py:check_email
Full text: `av expand <id>`.
