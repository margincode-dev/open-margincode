# tallyho/models.py

**av: recorded about `tallyho/models.py`** (by other tasks)
- rec:6842e3a6 attempt, open: Adding type: ignore comments around `OrderStatus` to quiet the checker hid a real Optional bug two callers up.
  anchors: tallyho/models.py:OrderStatus
- rec:2cf9dc3c decision, open: Log lines from `Customer` go through the logging module, never print(), so operators can filter them by logger name.
  anchors: tallyho/models.py:Customer
- rec:72186e7c decision, open: Log lines from `Order.remove` go through the logging module, never print(), so operators can filter them by logger name.
  anchors: tallyho/models.py:Order.remove
- rec:aa3b2015 note, open: Deprecation warnings from `Customer` are turned into errors in CI (filterwarnings = error), so fix them when they appear.
  anchors: tallyho/models.py:Customer
- rec:ab36139d attempt, open: Moving the imports inside `Product.__post_init__` to speed up start-up saved under a millisecond and confused the linter.
  anchors: tallyho/models.py:Product.__post_init__
- rec:8f03caec decision, open: Log lines from the `models` module go through the logging module, never print(), so operators can filter them by logger name.
  anchors: tallyho/models.py
- rec:08d84f81 attempt, open: Wrapping `Customer` in a bare try/except with a retry loop hid the real error and made the suite hang on the second pass.
  anchors: tallyho/models.py:Customer
Full text: `av expand <id>`.
Check them against the code; correct wrong ones with `av record --supersedes <id>`.
# tallyho/validate.py

**av: recorded about `tallyho/validate.py`** (by other tasks)
- rec:6015fd98 attempt, open: Tried calling `check_sku` twice to force a refresh; the second call returned the same stale object and nothing updated.
  anchors: tallyho/validate.py:check_sku
- rec:8ed52d45 attempt, open: Caching what `check_sku` returns in a module-level dict broke tests that expect a fresh value per case.
  anchors: tallyho/validate.py:check_sku
- rec:8b80cdeb decision, open: Tests for `check_sku` build their inputs with small factory helpers in conftest, not shared module-level objects.
  anchors: tallyho/validate.py:check_sku
- rec:a659ddca attempt, open: Adding type: ignore comments around `check_email` to quiet the checker hid a real Optional bug two callers up.
  anchors: tallyho/validate.py:check_email
- rec:c89e63c7 attempt, open: Tried calling `check_email` twice to force a refresh; the second call returned the same stale object and nothing updated.
  anchors: tallyho/validate.py:check_email
- rec:a16a1958 attempt, open: Caching what `check_email` returns in a module-level dict broke tests that expect a fresh value per case.
  anchors: tallyho/validate.py:check_email
- rec:ce891687 decision, open: Type hints on the `validate` module use the built-in generics (list[str], dict[str, int]), not the typing aliases.
  anchors: tallyho/validate.py
Full text: `av expand <id>`.
