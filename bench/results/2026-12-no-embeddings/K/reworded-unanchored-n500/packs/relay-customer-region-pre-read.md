# tallyho/models.py

**av: recorded about `tallyho/models.py`** (by other tasks)
- rec:80c73a60 decision, open: Log lines from `Customer` go through the logging module, never print(), so operators can filter them by logger name.
  anchors: tallyho/models.py:Customer
- rec:9ed5e8cd decision, open: Log lines from `Order.remove` go through the logging module, never print(), so operators can filter them by logger name.
  anchors: tallyho/models.py:Order.remove
- rec:3e9ab46c decision, open: Log lines from the `models` module go through the logging module, never print(), so operators can filter them by logger name.
  anchors: tallyho/models.py
- rec:f9d5eb90 decision, open: Log lines from `OrderLine.subtotal` go through the logging module, never print(), so operators can filter them by logger name.
  anchors: tallyho/models.py:OrderLine.subtotal
- rec:bfbee427 attempt, open: Replacing the loop in the `models` module with a comprehension made it shorter but much harder to step through in a debugger, so it was reverted.
  anchors: tallyho/models.py
- rec:4045e39c attempt, open: Adding type: ignore comments around `OrderStatus` to quiet the checker hid a real Optional bug two callers up.
  anchors: tallyho/models.py:OrderStatus
- rec:db39b08f attempt, open: Caching what the `models` module returns in a module-level dict broke tests that expect a fresh value per case.
  anchors: tallyho/models.py
Full text: `av expand <id>`.
Check them against the code; correct wrong ones with `av record --supersedes <id>`.
# tallyho/validate.py

**av: recorded about `tallyho/validate.py`** (by other tasks)
- rec:aa083adb attempt, open: Adding type: ignore comments around `check_email` to quiet the checker hid a real Optional bug two callers up.
  anchors: tallyho/validate.py:check_email
- rec:deec8627 attempt, open: Tried calling `check_email` twice to force a refresh; the second call returned the same stale object and nothing updated.
  anchors: tallyho/validate.py:check_email
- rec:c1dd8ae5 attempt, open: Adding type: ignore comments around the `validate` module to quiet the checker hid a real Optional bug two callers up.
  anchors: tallyho/validate.py
- rec:4023f4d2 attempt, open: Caching what `check_sku` returns in a module-level dict broke tests that expect a fresh value per case.
  anchors: tallyho/validate.py:check_sku
- rec:0d6fca7c attempt, open: Caching what `check_email` returns in a module-level dict broke tests that expect a fresh value per case.
  anchors: tallyho/validate.py:check_email
- rec:73326e2d attempt, open: Tried calling `check_sku` twice to force a refresh; the second call returned the same stale object and nothing updated.
  anchors: tallyho/validate.py:check_sku
- rec:093c1ba1 decision, open: Type hints on the `validate` module use the built-in generics (list[str], dict[str, int]), not the typing aliases.
  anchors: tallyho/validate.py
Full text: `av expand <id>`.
