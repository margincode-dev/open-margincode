# tallyho/repository.py

**av: recorded about `tallyho/repository.py`** (by other tasks)
- rec:6e5a1203 attempt, open: Replacing the loop in `Repository.save_order` with a comprehension made it shorter but much harder to step through in a debugger, so it was reverted.
  anchors: tallyho/repository.py:Repository.save_order
- rec:288e156d decision, open: Order ids are "o" plus a six-digit zero-padded sequence (o000001, o000002, ...): the store lists records in id order, so padded sequence ids keep listings chronological. No UUIDs.
  anchors: tallyho/repository.py:Repository
- rec:dfff65e7 decision, open: New optional parameters of `Repository.save_order` are keyword-only (after *), so call sites stay readable when options are added.
  anchors: tallyho/repository.py:Repository.save_order
- rec:acd40532 attempt, open: Adding type: ignore comments around `Repository._order_from_record` to quiet the checker hid a real Optional bug two callers up.
  anchors: tallyho/repository.py:Repository._order_from_record
- rec:1dca13db note, open: `Repository.save_order` is on the hot path of the nightly batch job; profile before adding work to it.
  anchors: tallyho/repository.py:Repository.save_order
- rec:e59d5cc3 note, open: Deprecation warnings from `Repository.orders` are turned into errors in CI (filterwarnings = error), so fix them when they appear.
  anchors: tallyho/repository.py:Repository.orders
Full text: `av expand <id>`.
Check them against the code; correct wrong ones with `av record --supersedes <id>`.
