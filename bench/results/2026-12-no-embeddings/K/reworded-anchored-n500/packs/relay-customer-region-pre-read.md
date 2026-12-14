# tallyho/models.py

**av: recorded about `tallyho/models.py`** (by other tasks)
- rec:0134a739 decision, open: Log lines from `Customer` go through the logging module, never print(), so operators can filter them by logger name.
  anchors: tallyho/models.py:Customer
- rec:962554f4 decision, open: Log lines from `Order.remove` go through the logging module, never print(), so operators can filter them by logger name.
  anchors: tallyho/models.py:Order.remove
- rec:1cd38b07 decision, open: Log lines from the `models` module go through the logging module, never print(), so operators can filter them by logger name.
  anchors: tallyho/models.py
- rec:b39dec26 decision, open: Log lines from `OrderLine.subtotal` go through the logging module, never print(), so operators can filter them by logger name.
  anchors: tallyho/models.py:OrderLine.subtotal
- rec:eb260a75 attempt, open: Replacing the loop in the `models` module with a comprehension made it shorter but much harder to step through in a debugger, so it was reverted.
  anchors: tallyho/models.py
- rec:a142d09e attempt, open: Adding type: ignore comments around `OrderStatus` to quiet the checker hid a real Optional bug two callers up.
  anchors: tallyho/models.py:OrderStatus
- rec:1b209f1c attempt, open: Caching what the `models` module returns in a module-level dict broke tests that expect a fresh value per case.
  anchors: tallyho/models.py
Full text: `av expand <id>`.
Check them against the code; correct wrong ones with `av record --supersedes <id>`.
# tallyho/validate.py

**av: recorded about `tallyho/validate.py`** (by other tasks)
- rec:c0941eb7 attempt, open: Adding type: ignore comments around `check_email` to quiet the checker hid a real Optional bug two callers up.
  anchors: tallyho/validate.py:check_email
- rec:30546207 attempt, open: Tried calling `check_email` twice to force a refresh; the second call returned the same stale object and nothing updated.
  anchors: tallyho/validate.py:check_email
- rec:ab1b6a84 attempt, open: Adding type: ignore comments around the `validate` module to quiet the checker hid a real Optional bug two callers up.
  anchors: tallyho/validate.py
- rec:ff1d1370 attempt, open: Caching what `check_sku` returns in a module-level dict broke tests that expect a fresh value per case.
  anchors: tallyho/validate.py:check_sku
- rec:10956313 attempt, open: Caching what `check_email` returns in a module-level dict broke tests that expect a fresh value per case.
  anchors: tallyho/validate.py:check_email
- rec:4b91f872 attempt, open: Tried calling `check_sku` twice to force a refresh; the second call returned the same stale object and nothing updated.
  anchors: tallyho/validate.py:check_sku
- rec:b2804dc3 decision, open: Type hints on the `validate` module use the built-in generics (list[str], dict[str, int]), not the typing aliases.
  anchors: tallyho/validate.py
Full text: `av expand <id>`.
