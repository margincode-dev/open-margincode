# tallyho/models.py

**av: recorded about `tallyho/models.py`** (by other tasks)
- rec:69dad65b attempt, open: Wrapping `Customer` in a bare try/except with a retry loop hid the real error and made the suite hang on the second pass.
  anchors: tallyho/models.py:Customer
- rec:4d866246 note, open: Deprecation warnings from `Customer` are turned into errors in CI (filterwarnings = error), so fix them when they appear.
  anchors: tallyho/models.py:Customer
- rec:38127913 note, open: Deprecation warnings from `Customer.__post_init__` are turned into errors in CI (filterwarnings = error), so fix them when they appear.
  anchors: tallyho/models.py:Customer.__post_init__
- rec:bc53982e attempt, open: Wrapping `Order.currency` in a bare try/except with a retry loop hid the real error and made the suite hang on the second pass.
  anchors: tallyho/models.py:Order.currency
- rec:01e57d00 decision, open: Log lines from `Customer` go through the logging module, never print(), so operators can filter them by logger name.
  anchors: tallyho/models.py:Customer
- rec:fe546945 note, open: Deprecation warnings from `OrderLine` are turned into errors in CI (filterwarnings = error), so fix them when they appear.
  anchors: tallyho/models.py:OrderLine
Full text: `av expand <id>`.
Check them against the code; correct wrong ones with `av record --supersedes <id>`.
# tallyho/validate.py

**av: recorded about `tallyho/validate.py`** (by other tasks)
- rec:4b7c472c decision, open: Tests for `check_region` build their inputs with small factory helpers in conftest, not shared module-level objects.
  anchors: tallyho/validate.py:check_region
- rec:c98f7627 note, open: The `validate` module reads files as UTF-8 explicitly; the platform default encoding differs on the Windows build agents.
  anchors: tallyho/validate.py
- rec:9cc3f9b0 attempt, open: Adding type: ignore comments around the `validate` module to quiet the checker hid a real Optional bug two callers up.
  anchors: tallyho/validate.py
- rec:bb2fabf0 decision, open: Type hints on the `validate` module use the built-in generics (list[str], dict[str, int]), not the typing aliases.
  anchors: tallyho/validate.py
- rec:67db3c7e attempt, open: Adding type: ignore comments around `check_email` to quiet the checker hid a real Optional bug two callers up.
  anchors: tallyho/validate.py:check_email
- rec:91e266e7 attempt, open: Tried calling `check_email` twice to force a refresh; the second call returned the same stale object and nothing updated.
  anchors: tallyho/validate.py:check_email
- rec:dd7999ef attempt, open: Caching what `check_sku` returns in a module-level dict broke tests that expect a fresh value per case.
  anchors: tallyho/validate.py:check_sku
Full text: `av expand <id>`.
