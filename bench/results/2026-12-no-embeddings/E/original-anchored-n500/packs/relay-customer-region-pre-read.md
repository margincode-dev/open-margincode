# tallyho/models.py

**av: recorded about `tallyho/models.py`** (by other tasks)
- rec:5e594379 attempt, open: Wrapping `Customer` in a bare try/except with a retry loop hid the real error and made the suite hang on the second pass.
  anchors: tallyho/models.py:Customer
- rec:c89b30b1 note, open: Deprecation warnings from `Customer` are turned into errors in CI (filterwarnings = error), so fix them when they appear.
  anchors: tallyho/models.py:Customer
- rec:ceff03e7 note, open: Deprecation warnings from `Customer.__post_init__` are turned into errors in CI (filterwarnings = error), so fix them when they appear.
  anchors: tallyho/models.py:Customer.__post_init__
- rec:3d0d6a1e decision, open: Tests for `Customer.__post_init__` build their inputs with small factory helpers in conftest, not shared module-level objects.
  anchors: tallyho/models.py:Customer.__post_init__
- rec:05625ba7 note, open: Benchmarks for `Customer` are in a separate, manual job; the unit tests must not depend on timing.
  anchors: tallyho/models.py:Customer
- rec:aed3604b decision, open: Constants that `Customer.__post_init__` depends on live at the top of its module in UPPER_CASE, not as magic numbers inline.
  anchors: tallyho/models.py:Customer.__post_init__
Full text: `av expand <id>`.
Check them against the code; correct wrong ones with `av record --supersedes <id>`.
# tallyho/validate.py

**av: recorded about `tallyho/validate.py`** (by other tasks)
- rec:6976e42b attempt, open: Tried calling `check_sku` twice to force a refresh; the second call returned the same stale object and nothing updated.
  anchors: tallyho/validate.py:check_sku
- rec:df90b7ff decision, open: Tests for `check_region` build their inputs with small factory helpers in conftest, not shared module-level objects.
  anchors: tallyho/validate.py:check_region
- rec:52492061 attempt, open: Caching what `check_sku` returns in a module-level dict broke tests that expect a fresh value per case.
  anchors: tallyho/validate.py:check_sku
- rec:ec512b61 note, open: The `validate` module reads files as UTF-8 explicitly; the platform default encoding differs on the Windows build agents.
  anchors: tallyho/validate.py
- rec:4e8eab7f attempt, open: Adding type: ignore comments around the `validate` module to quiet the checker hid a real Optional bug two callers up.
  anchors: tallyho/validate.py
- rec:d229fef1 decision, open: Type hints on the `validate` module use the built-in generics (list[str], dict[str, int]), not the typing aliases.
  anchors: tallyho/validate.py
- rec:0ad7d605 attempt, open: Adding type: ignore comments around `check_email` to quiet the checker hid a real Optional bug two callers up.
  anchors: tallyho/validate.py:check_email
- rec:ddec2171 attempt, open: Tried calling `check_email` twice to force a refresh; the second call returned the same stale object and nothing updated.
  anchors: tallyho/validate.py:check_email
Full text: `av expand <id>`.
