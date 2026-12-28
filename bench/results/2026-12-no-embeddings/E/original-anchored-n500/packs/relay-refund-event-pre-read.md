# tallyho/workflow.py

**av: recorded about `tallyho/workflow.py`** (by other tasks)
- rec:ca0e3407 note, open: Deprecation warnings from `Workflow.cancel` are turned into errors in CI (filterwarnings = error), so fix them when they appear.
  anchors: tallyho/workflow.py:Workflow.cancel
- rec:9de048a7 note, open: `Workflow._move` is on the hot path of the nightly batch job; profile before adding work to it.
  anchors: tallyho/workflow.py:Workflow._move
- rec:ba0df20d attempt, open: Adding type: ignore comments around `Workflow.pay` to quiet the checker hid a real Optional bug two callers up.
  anchors: tallyho/workflow.py:Workflow.pay
- rec:78918321 decision, open: `Workflow.pay` keeps its docstring as the one place its behaviour is described; the README only links to it.
  anchors: tallyho/workflow.py:Workflow.pay
- rec:0569ddac note, open: `Workflow.pay` is on the hot path of the nightly batch job; profile before adding work to it.
  anchors: tallyho/workflow.py:Workflow.pay
- rec:df2f1172 attempt, open: Adding type: ignore comments around `Workflow.__init__` to quiet the checker hid a real Optional bug two callers up.
  anchors: tallyho/workflow.py:Workflow.__init__
- rec:f69b57cf decision, open: New optional parameters of `Workflow.cancel` are keyword-only (after *), so call sites stay readable when options are added.
  anchors: tallyho/workflow.py:Workflow.cancel
Full text: `av expand <id>`.
Check them against the code; correct wrong ones with `av record --supersedes <id>`.
# tallyho/models.py

**av: recorded about `tallyho/models.py`** (by other tasks)
- rec:6c30914c note, open: Deprecation warnings from `Order.to_dict` are turned into errors in CI (filterwarnings = error), so fix them when they appear.
  anchors: tallyho/models.py:Order.to_dict
- rec:2bd1c840 note, open: Deprecation warnings from `OrderLine` are turned into errors in CI (filterwarnings = error), so fix them when they appear.
  anchors: tallyho/models.py:OrderLine
- rec:32d22850 attempt, open: Adding type: ignore comments around `OrderStatus` to quiet the checker hid a real Optional bug two callers up.
  anchors: tallyho/models.py:OrderStatus
- rec:d6d17d85 note, open: `Order.subtotal` is on the hot path of the nightly batch job; profile before adding work to it.
  anchors: tallyho/models.py:Order.subtotal
- rec:a77c57fa note, open: `Order.currency` is on the hot path of the nightly batch job; profile before adding work to it.
  anchors: tallyho/models.py:Order.currency
- rec:dd3330ec decision, open: New optional parameters of `OrderLine.subtotal` are keyword-only (after *), so call sites stay readable when options are added.
  anchors: tallyho/models.py:OrderLine.subtotal
- rec:cb1dc186 decision, open: New optional parameters of `Order.to_dict` are keyword-only (after *), so call sites stay readable when options are added.
  anchors: tallyho/models.py:Order.to_dict
Full text: `av expand <id>`.
