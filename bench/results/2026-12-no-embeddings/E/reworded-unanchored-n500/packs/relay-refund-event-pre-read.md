# tallyho/workflow.py

**av: recorded about `tallyho/workflow.py`** (by other tasks)
- rec:d083ee15 note, open: Deprecation warnings from `Workflow` are turned into errors in CI (filterwarnings = error), so fix them when they appear.
  anchors: tallyho/workflow.py:Workflow
- rec:31b15b84 note, open: `Workflow._move` is on the hot path of the nightly batch job; profile before adding work to it.
  anchors: tallyho/workflow.py:Workflow._move
- rec:697a4771 note, open: Remember `Workflow._move` is not thread-safe; each worker needs its own instance or an external lock.
  anchors: tallyho/workflow.py:Workflow._move
- rec:5e4105d4 note, open: `Workflow.pay` is on the hot path of the nightly batch job; profile before adding work to it.
  anchors: tallyho/workflow.py:Workflow.pay
- rec:57b34664 note, open: Deprecation warnings from `Workflow.cancel` are turned into errors in CI (filterwarnings = error), so fix them when they appear.
  anchors: tallyho/workflow.py:Workflow.cancel
- rec:da35222e decision, open: `Workflow.pay` keeps its docstring as the one place its behaviour is described; the README only links to it.
  anchors: tallyho/workflow.py:Workflow.pay
- rec:61b6e3ba attempt, open: Replacing the loop in `Workflow.ship` with a comprehension made it shorter but much harder to step through in a debugger, so it was reverted.
  anchors: tallyho/workflow.py:Workflow.ship
Full text: `av expand <id>`.
Check them against the code; correct wrong ones with `av record --supersedes <id>`.
# tallyho/models.py

**av: recorded about `tallyho/models.py`** (by other tasks)
- rec:0433e324 note, open: `Order.subtotal` is on the hot path of the nightly batch job; profile before adding work to it.
  anchors: tallyho/models.py:Order.subtotal
- rec:6b2e3d74 note, open: Deprecation warnings from `Customer` are turned into errors in CI (filterwarnings = error), so fix them when they appear.
  anchors: tallyho/models.py:Customer
- rec:cf1e6ed0 note, open: `Order.currency` is on the hot path of the nightly batch job; profile before adding work to it.
  anchors: tallyho/models.py:Order.currency
- rec:28d4d569 decision, open: New optional parameters of `OrderLine.subtotal` are keyword-only (after *), so call sites stay readable when options are added.
  anchors: tallyho/models.py:OrderLine.subtotal
- rec:dd295b03 note, open: Deprecation warnings from `Customer.__post_init__` are turned into errors in CI (filterwarnings = error), so fix them when they appear.
  anchors: tallyho/models.py:Customer.__post_init__
- rec:3d97a579 note, open: Deprecation warnings from `OrderLine` are turned into errors in CI (filterwarnings = error), so fix them when they appear.
  anchors: tallyho/models.py:OrderLine
- rec:33c90076 note, open: Deprecation warnings from `Order.to_dict` are turned into errors in CI (filterwarnings = error), so fix them when they appear.
  anchors: tallyho/models.py:Order.to_dict
Full text: `av expand <id>`.
