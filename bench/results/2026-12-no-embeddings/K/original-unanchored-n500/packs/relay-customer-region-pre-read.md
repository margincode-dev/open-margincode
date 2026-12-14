# tallyho/models.py

**av: recorded about `tallyho/models.py`** (by other tasks)
- rec:6a6039c0 attempt, open: Wrapping `Customer` in a bare try/except with a retry loop hid the real error and made the suite hang on the second pass.
  anchors: tallyho/models.py:Customer
- rec:dab602b4 note, open: Deprecation warnings from `Customer` are turned into errors in CI (filterwarnings = error), so fix them when they appear.
  anchors: tallyho/models.py:Customer
- rec:c2bcd100 note, open: Deprecation warnings from `Customer.__post_init__` are turned into errors in CI (filterwarnings = error), so fix them when they appear.
  anchors: tallyho/models.py:Customer.__post_init__
- rec:d808ca4d attempt, open: Wrapping `Order.currency` in a bare try/except with a retry loop hid the real error and made the suite hang on the second pass.
  anchors: tallyho/models.py:Order.currency
- rec:443ab3bd decision, open: Log lines from `Customer` go through the logging module, never print(), so operators can filter them by logger name.
  anchors: tallyho/models.py:Customer
- rec:873ac4f1 note, open: Deprecation warnings from `OrderLine` are turned into errors in CI (filterwarnings = error), so fix them when they appear.
  anchors: tallyho/models.py:OrderLine
Full text: `av expand <id>`.
Check them against the code; correct wrong ones with `av record --supersedes <id>`.
# tallyho/validate.py

**av: recorded about `tallyho/validate.py`** (by other tasks)
- rec:e827526a decision, open: Tests for `check_region` build their inputs with small factory helpers in conftest, not shared module-level objects.
  anchors: tallyho/validate.py:check_region
- rec:a80c46cc note, open: The `validate` module reads files as UTF-8 explicitly; the platform default encoding differs on the Windows build agents.
  anchors: tallyho/validate.py
- rec:264b354c attempt, open: Adding type: ignore comments around the `validate` module to quiet the checker hid a real Optional bug two callers up.
  anchors: tallyho/validate.py
- rec:0277d9a7 decision, open: Type hints on the `validate` module use the built-in generics (list[str], dict[str, int]), not the typing aliases.
  anchors: tallyho/validate.py
- rec:9ba90c7a attempt, open: Adding type: ignore comments around `check_email` to quiet the checker hid a real Optional bug two callers up.
  anchors: tallyho/validate.py:check_email
- rec:8adb8801 attempt, open: Tried calling `check_email` twice to force a refresh; the second call returned the same stale object and nothing updated.
  anchors: tallyho/validate.py:check_email
- rec:650ff0e4 attempt, open: Caching what `check_sku` returns in a module-level dict broke tests that expect a fresh value per case.
  anchors: tallyho/validate.py:check_sku
Full text: `av expand <id>`.
