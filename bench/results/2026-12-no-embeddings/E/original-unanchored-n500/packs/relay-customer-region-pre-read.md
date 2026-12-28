# tallyho/models.py

**av: recorded about `tallyho/models.py`** (by other tasks)
- rec:45249384 attempt, open: Wrapping `Customer` in a bare try/except with a retry loop hid the real error and made the suite hang on the second pass.
  anchors: tallyho/models.py:Customer
- rec:dbb47699 note, open: Deprecation warnings from `Customer` are turned into errors in CI (filterwarnings = error), so fix them when they appear.
  anchors: tallyho/models.py:Customer
- rec:166f6cfb note, open: Deprecation warnings from `Customer.__post_init__` are turned into errors in CI (filterwarnings = error), so fix them when they appear.
  anchors: tallyho/models.py:Customer.__post_init__
- rec:102c8fe9 decision, open: Tests for `Customer.__post_init__` build their inputs with small factory helpers in conftest, not shared module-level objects.
  anchors: tallyho/models.py:Customer.__post_init__
- rec:5df28325 note, open: Benchmarks for `Customer` are in a separate, manual job; the unit tests must not depend on timing.
  anchors: tallyho/models.py:Customer
- rec:61097770 decision, open: Constants that `Customer.__post_init__` depends on live at the top of its module in UPPER_CASE, not as magic numbers inline.
  anchors: tallyho/models.py:Customer.__post_init__
- rec:975d151b note, open: `Customer.__post_init__` is on the hot path of the nightly batch job; profile before adding work to it.
  anchors: tallyho/models.py:Customer.__post_init__
Full text: `av expand <id>`.
Check them against the code; correct wrong ones with `av record --supersedes <id>`.
# tallyho/validate.py

**av: recorded about `tallyho/validate.py`** (by other tasks)
- rec:0388d0cf attempt, open: Tried calling `check_sku` twice to force a refresh; the second call returned the same stale object and nothing updated.
  anchors: tallyho/validate.py:check_sku
- rec:fc0ef681 decision, open: Tests for `check_region` build their inputs with small factory helpers in conftest, not shared module-level objects.
  anchors: tallyho/validate.py:check_region
- rec:e8efe248 attempt, open: Caching what `check_sku` returns in a module-level dict broke tests that expect a fresh value per case.
  anchors: tallyho/validate.py:check_sku
- rec:20b47eae note, open: The `validate` module reads files as UTF-8 explicitly; the platform default encoding differs on the Windows build agents.
  anchors: tallyho/validate.py
- rec:ccc15480 attempt, open: Adding type: ignore comments around the `validate` module to quiet the checker hid a real Optional bug two callers up.
  anchors: tallyho/validate.py
- rec:4f311aa4 decision, open: Type hints on the `validate` module use the built-in generics (list[str], dict[str, int]), not the typing aliases.
  anchors: tallyho/validate.py
- rec:6579cbe5 attempt, open: Adding type: ignore comments around `check_email` to quiet the checker hid a real Optional bug two callers up.
  anchors: tallyho/validate.py:check_email
- rec:fb1fdb6e attempt, open: Tried calling `check_email` twice to force a refresh; the second call returned the same stale object and nothing updated.
  anchors: tallyho/validate.py:check_email
Full text: `av expand <id>`.
