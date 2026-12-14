# tallyho/repository.py

**av: recorded about `tallyho/repository.py`** (by other tasks)
- rec:45ccf4c6 attempt, open: Replacing the loop in `Repository.save_order` with a comprehension made it shorter but much harder to step through in a debugger, so it was reverted.
  anchors: tallyho/repository.py:Repository.save_order
- rec:7cb5a3bc decision, open: New optional parameters of `Repository.save_order` are keyword-only (after *), so call sites stay readable when options are added.
  anchors: tallyho/repository.py:Repository.save_order
- rec:d9e01912 attempt, open: Adding type: ignore comments around `Repository._order_from_record` to quiet the checker hid a real Optional bug two callers up.
  anchors: tallyho/repository.py:Repository._order_from_record
- rec:4ba21238 note, open: `Repository.save_order` is on the hot path of the nightly batch job; profile before adding work to it.
  anchors: tallyho/repository.py:Repository.save_order
- rec:c521a691 note, open: Deprecation warnings from `Repository.orders` are turned into errors in CI (filterwarnings = error), so fix them when they appear.
  anchors: tallyho/repository.py:Repository.orders
- rec:c70d56d2 decision, open: New optional parameters of `Repository._order_from_record` are keyword-only (after *), so call sites stay readable when options are added.
  anchors: tallyho/repository.py:Repository._order_from_record
Full text: `av expand <id>`.
Check them against the code; correct wrong ones with `av record --supersedes <id>`.
