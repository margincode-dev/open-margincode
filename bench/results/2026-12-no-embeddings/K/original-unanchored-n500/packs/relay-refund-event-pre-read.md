# tallyho/workflow.py

**av: recorded about `tallyho/workflow.py`** (by other tasks)
- rec:bc6406e6 note, open: Deprecation warnings from `Workflow` are turned into errors in CI (filterwarnings = error), so fix them when they appear.
  anchors: tallyho/workflow.py:Workflow
- rec:af32cbe6 note, open: Deprecation warnings from `Workflow.cancel` are turned into errors in CI (filterwarnings = error), so fix them when they appear.
  anchors: tallyho/workflow.py:Workflow.cancel
- rec:a3baefac note, open: Remember `Workflow._move` is not thread-safe; each worker needs its own instance or an external lock.
  anchors: tallyho/workflow.py:Workflow._move
- rec:658fdb46 note, open: `Workflow._move` reads files as UTF-8 explicitly; the platform default encoding differs on the Windows build agents.
  anchors: tallyho/workflow.py:Workflow._move
- rec:ea7062e8 note, open: `Workflow._move` is on the hot path of the nightly batch job; profile before adding work to it.
  anchors: tallyho/workflow.py:Workflow._move
- rec:4fb22bed decision, open: Type hints on `Workflow._move` use the built-in generics (list[str], dict[str, int]), not the typing aliases.
  anchors: tallyho/workflow.py:Workflow._move
- rec:9b85ec50 attempt, open: Adding type: ignore comments around `Workflow.pay` to quiet the checker hid a real Optional bug two callers up.
  anchors: tallyho/workflow.py:Workflow.pay
Full text: `av expand <id>`.
Check them against the code; correct wrong ones with `av record --supersedes <id>`.
# tallyho/models.py

**av: recorded about `tallyho/models.py`** (by other tasks)
- rec:5facc9b8 note, open: Deprecation warnings from `OrderLine` are turned into errors in CI (filterwarnings = error), so fix them when they appear.
  anchors: tallyho/models.py:OrderLine
- rec:b639a7a4 note, open: Deprecation warnings from `Order.to_dict` are turned into errors in CI (filterwarnings = error), so fix them when they appear.
  anchors: tallyho/models.py:Order.to_dict
- rec:8ffac953 note, open: Deprecation warnings from `Customer` are turned into errors in CI (filterwarnings = error), so fix them when they appear.
  anchors: tallyho/models.py:Customer
- rec:a3eb3631 note, open: Deprecation warnings from `Customer.__post_init__` are turned into errors in CI (filterwarnings = error), so fix them when they appear.
  anchors: tallyho/models.py:Customer.__post_init__
- rec:6f1dda52 note, open: Remember `OrderStatus` is not thread-safe; each worker needs its own instance or an external lock.
  anchors: tallyho/models.py:OrderStatus
- rec:6ca3fc4f note, open: Benchmarks for `OrderStatus` are in a separate, manual job; the unit tests must not depend on timing.
  anchors: tallyho/models.py:OrderStatus
- rec:ce0338a6 attempt, open: Adding type: ignore comments around `OrderStatus` to quiet the checker hid a real Optional bug two callers up.
  anchors: tallyho/models.py:OrderStatus
Full text: `av expand <id>`.
