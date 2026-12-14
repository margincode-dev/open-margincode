# tallyho/workflow.py

**av: recorded about `tallyho/workflow.py`** (by other tasks)
- rec:a36d1d9e note, open: Deprecation warnings from `Workflow` are turned into errors in CI (filterwarnings = error), so fix them when they appear.
  anchors: tallyho/workflow.py:Workflow
- rec:4ac4cc83 note, open: `Workflow._move` is on the hot path of the nightly batch job; profile before adding work to it.
  anchors: tallyho/workflow.py:Workflow._move
- rec:167bc91b note, open: Remember `Workflow._move` is not thread-safe; each worker needs its own instance or an external lock.
  anchors: tallyho/workflow.py:Workflow._move
- rec:04d6f628 decision, open: `Workflow.pay` keeps its docstring as the one place its behaviour is described; the README only links to it.
  anchors: tallyho/workflow.py:Workflow.pay
- rec:aab45510 note, open: `Workflow.pay` is on the hot path of the nightly batch job; profile before adding work to it.
  anchors: tallyho/workflow.py:Workflow.pay
- rec:6c82bacd attempt, open: Adding type: ignore comments around `Workflow.__init__` to quiet the checker hid a real Optional bug two callers up.
  anchors: tallyho/workflow.py:Workflow.__init__
- rec:d6a98daa attempt, open: Replacing the loop in `Workflow.ship` with a comprehension made it shorter but much harder to step through in a debugger, so it was reverted.
  anchors: tallyho/workflow.py:Workflow.ship
Full text: `av expand <id>`.
Check them against the code; correct wrong ones with `av record --supersedes <id>`.
# tallyho/models.py

**av: recorded about `tallyho/models.py`** (by other tasks)
- rec:2693a1f3 note, open: `Order.subtotal` is on the hot path of the nightly batch job; profile before adding work to it.
  anchors: tallyho/models.py:Order.subtotal
- rec:76fbcf8b note, open: Deprecation warnings from `Customer` are turned into errors in CI (filterwarnings = error), so fix them when they appear.
  anchors: tallyho/models.py:Customer
- rec:f449f9e0 note, open: `Order.currency` is on the hot path of the nightly batch job; profile before adding work to it.
  anchors: tallyho/models.py:Order.currency
- rec:53bbc0f0 decision, open: New optional parameters of `OrderLine.subtotal` are keyword-only (after *), so call sites stay readable when options are added.
  anchors: tallyho/models.py:OrderLine.subtotal
- rec:1b38a950 note, open: Deprecation warnings from `Customer.__post_init__` are turned into errors in CI (filterwarnings = error), so fix them when they appear.
  anchors: tallyho/models.py:Customer.__post_init__
- rec:0269bee0 note, open: Deprecation warnings from `OrderLine` are turned into errors in CI (filterwarnings = error), so fix them when they appear.
  anchors: tallyho/models.py:OrderLine
- rec:ff956b6e note, open: Deprecation warnings from `Order.to_dict` are turned into errors in CI (filterwarnings = error), so fix them when they appear.
  anchors: tallyho/models.py:Order.to_dict
Full text: `av expand <id>`.
