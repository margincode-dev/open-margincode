# tallyho/workflow.py

**av: recorded about `tallyho/workflow.py`** (by other tasks)
- rec:097fd6ae note, open: Deprecation warnings from `Workflow` are turned into errors in CI (filterwarnings = error), so fix them when they appear.
  anchors: tallyho/workflow.py:Workflow
- rec:b2a0338a note, open: Deprecation warnings from `Workflow.cancel` are turned into errors in CI (filterwarnings = error), so fix them when they appear.
  anchors: tallyho/workflow.py:Workflow.cancel
- rec:e5a016ff note, open: Remember `Workflow._move` is not thread-safe; each worker needs its own instance or an external lock.
  anchors: tallyho/workflow.py:Workflow._move
- rec:9a963c0b note, open: `Workflow._move` reads files as UTF-8 explicitly; the platform default encoding differs on the Windows build agents.
  anchors: tallyho/workflow.py:Workflow._move
- rec:76646f68 note, open: `Workflow._move` is on the hot path of the nightly batch job; profile before adding work to it.
  anchors: tallyho/workflow.py:Workflow._move
- rec:c79c1a5d decision, open: Type hints on `Workflow._move` use the built-in generics (list[str], dict[str, int]), not the typing aliases.
  anchors: tallyho/workflow.py:Workflow._move
- rec:f6711dcc attempt, open: Adding type: ignore comments around `Workflow.pay` to quiet the checker hid a real Optional bug two callers up.
  anchors: tallyho/workflow.py:Workflow.pay
Full text: `av expand <id>`.
Check them against the code; correct wrong ones with `av record --supersedes <id>`.
# tallyho/models.py

**av: recorded about `tallyho/models.py`** (by other tasks)
- rec:0d7eca36 note, open: Deprecation warnings from `Customer` are turned into errors in CI (filterwarnings = error), so fix them when they appear.
  anchors: tallyho/models.py:Customer
- rec:204c29ea note, open: Deprecation warnings from `Customer.__post_init__` are turned into errors in CI (filterwarnings = error), so fix them when they appear.
  anchors: tallyho/models.py:Customer.__post_init__
- rec:a409de3f note, open: Deprecation warnings from `OrderLine` are turned into errors in CI (filterwarnings = error), so fix them when they appear.
  anchors: tallyho/models.py:OrderLine
- rec:613261c5 note, open: Deprecation warnings from `Order.to_dict` are turned into errors in CI (filterwarnings = error), so fix them when they appear.
  anchors: tallyho/models.py:Order.to_dict
- rec:e086c319 note, open: Remember `OrderStatus` is not thread-safe; each worker needs its own instance or an external lock.
  anchors: tallyho/models.py:OrderStatus
- rec:23773f83 note, open: Benchmarks for `OrderStatus` are in a separate, manual job; the unit tests must not depend on timing.
  anchors: tallyho/models.py:OrderStatus
- rec:2ed75493 attempt, open: Adding type: ignore comments around `OrderStatus` to quiet the checker hid a real Optional bug two callers up.
  anchors: tallyho/models.py:OrderStatus
Full text: `av expand <id>`.
