# tallyho/workflow.py

**av: recorded about `tallyho/workflow.py`** (by other tasks)
- rec:49c31c89 note, open: Deprecation warnings from `Workflow.cancel` are turned into errors in CI (filterwarnings = error), so fix them when they appear.
  anchors: tallyho/workflow.py:Workflow.cancel
- rec:38447625 note, open: `Workflow._move` is on the hot path of the nightly batch job; profile before adding work to it.
  anchors: tallyho/workflow.py:Workflow._move
- rec:5861413c attempt, open: Adding type: ignore comments around `Workflow.pay` to quiet the checker hid a real Optional bug two callers up.
  anchors: tallyho/workflow.py:Workflow.pay
- rec:402b98ae note, open: Deprecation warnings from `Workflow` are turned into errors in CI (filterwarnings = error), so fix them when they appear.
  anchors: tallyho/workflow.py:Workflow
- rec:1e31c951 note, open: `Workflow.pay` is on the hot path of the nightly batch job; profile before adding work to it.
  anchors: tallyho/workflow.py:Workflow.pay
- rec:cf84e342 decision, open: New optional parameters of `Workflow.cancel` are keyword-only (after *), so call sites stay readable when options are added.
  anchors: tallyho/workflow.py:Workflow.cancel
- rec:1a1ac2af note, open: Remember `Workflow._move` is not thread-safe; each worker needs its own instance or an external lock.
  anchors: tallyho/workflow.py:Workflow._move
Full text: `av expand <id>`.
Check them against the code; correct wrong ones with `av record --supersedes <id>`.
# tallyho/models.py

**av: recorded about `tallyho/models.py`** (by other tasks)
- rec:6fbe7e3f note, open: Deprecation warnings from `Order.to_dict` are turned into errors in CI (filterwarnings = error), so fix them when they appear.
  anchors: tallyho/models.py:Order.to_dict
- rec:17ffa331 note, open: Deprecation warnings from `OrderLine` are turned into errors in CI (filterwarnings = error), so fix them when they appear.
  anchors: tallyho/models.py:OrderLine
- rec:51152198 attempt, open: Adding type: ignore comments around `OrderStatus` to quiet the checker hid a real Optional bug two callers up.
  anchors: tallyho/models.py:OrderStatus
- rec:7b934ce7 note, open: `Order.subtotal` is on the hot path of the nightly batch job; profile before adding work to it.
  anchors: tallyho/models.py:Order.subtotal
- rec:626f725f note, open: `Order.currency` is on the hot path of the nightly batch job; profile before adding work to it.
  anchors: tallyho/models.py:Order.currency
- rec:30c0661f decision, open: New optional parameters of `OrderLine.subtotal` are keyword-only (after *), so call sites stay readable when options are added.
  anchors: tallyho/models.py:OrderLine.subtotal
- rec:7f39a653 decision, open: New optional parameters of `Order.to_dict` are keyword-only (after *), so call sites stay readable when options are added.
  anchors: tallyho/models.py:Order.to_dict
Full text: `av expand <id>`.
