# tallyho/models.py

**av: recorded about `tallyho/models.py`** (by other tasks)
- rec:48aeab54 decision, open: Constants that `Product` depends on live at the top of its module in UPPER_CASE, not as magic numbers inline.
  anchors: tallyho/models.py:Product
- rec:bee9722d decision, open: Type hints on `Product` use the built-in generics (list[str], dict[str, int]), not the typing aliases.
  anchors: tallyho/models.py:Product
- rec:af2630d2 attempt, open: Caching what `Product.__post_init__` returns in a module-level dict broke tests that expect a fresh value per case.
  anchors: tallyho/models.py:Product.__post_init__
- rec:53e12131 decision, open: Tests for `Product` build their inputs with small factory helpers in conftest, not shared module-level objects.
  anchors: tallyho/models.py:Product
- rec:082a6985 attempt, open: Moving the imports inside `Product.__post_init__` to speed up start-up saved under a millisecond and confused the linter.
  anchors: tallyho/models.py:Product.__post_init__
- rec:b3d0f800 note, open: Remember the `models` module is not thread-safe; each worker needs its own instance or an external lock.
  anchors: tallyho/models.py
- rec:764806e3 note, open: Remember `OrderStatus` is not thread-safe; each worker needs its own instance or an external lock.
  anchors: tallyho/models.py:OrderStatus
Full text: `av expand <id>`.
Check them against the code; correct wrong ones with `av record --supersedes <id>`.
