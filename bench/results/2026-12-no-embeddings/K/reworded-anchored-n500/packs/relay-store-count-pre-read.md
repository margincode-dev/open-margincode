# tallyho/store/base.py

**av: recorded about `tallyho/store/base.py`** (by other tasks)
- rec:15961161 note, open: Remember `RecordStore.put_many` is not thread-safe; each worker needs its own instance or an external lock.
  anchors: tallyho/store/base.py:RecordStore.put_many
- rec:ef7631b4 note, open: Benchmarks for `RecordStore.put_many` are in a separate, manual job; the unit tests must not depend on timing.
  anchors: tallyho/store/base.py:RecordStore.put_many
- rec:c1362fe2 attempt, open: Adding type: ignore comments around `RecordStore.put_many` to quiet the checker hid a real Optional bug two callers up.
  anchors: tallyho/store/base.py:RecordStore.put_many
- rec:6f9e5c81 note, open: Deprecation warnings from `RecordStore.put_many` are turned into errors in CI (filterwarnings = error), so fix them when they appear.
  anchors: tallyho/store/base.py:RecordStore.put_many
- rec:2e38acff note, open: `RecordStore.put_many` is on the hot path of the nightly batch job; profile before adding work to it.
  anchors: tallyho/store/base.py:RecordStore.put_many
- rec:b4a6a8bc decision, open: New optional parameters of `RecordStore.put_many` are keyword-only (after *), so call sites stay readable when options are added.
  anchors: tallyho/store/base.py:RecordStore.put_many
Full text: `av expand <id>`.
Check them against the code; correct wrong ones with `av record --supersedes <id>`.
# tallyho/store/memory.py

**av: recorded about `tallyho/store/memory.py`** (by other tasks)
- rec:06405a56 attempt, open: Caching what `MemoryStore.delete` returns in a module-level dict broke tests that expect a fresh value per case.
  anchors: tallyho/store/memory.py:MemoryStore.delete
- rec:1e30e8a0 attempt, open: Adding type: ignore comments around `MemoryStore.list_page` to quiet the checker hid a real Optional bug two callers up.
  anchors: tallyho/store/memory.py:MemoryStore.list_page
- rec:c3653da0 attempt, open: Caching what `MemoryStore.list_page` returns in a module-level dict broke tests that expect a fresh value per case.
  anchors: tallyho/store/memory.py:MemoryStore.list_page
- rec:d407fa6f decision, open: Constants that `MemoryStore.__init__` depends on live at the top of its module in UPPER_CASE, not as magic numbers inline.
  anchors: tallyho/store/memory.py:MemoryStore.__init__
- rec:0a9d1f6e decision, open: Log lines from `MemoryStore.put` go through the logging module, never print(), so operators can filter them by logger name.
  anchors: tallyho/store/memory.py:MemoryStore.put
- rec:5d7aa19c decision, open: Log lines from the `memory` module go through the logging module, never print(), so operators can filter them by logger name.
  anchors: tallyho/store/memory.py
- rec:d9ab1c6e decision, open: Constants that `MemoryStore.list_page` depends on live at the top of its module in UPPER_CASE, not as magic numbers inline.
  anchors: tallyho/store/memory.py:MemoryStore.list_page
Full text: `av expand <id>`.
# tallyho/store/jsonfile.py

**av: recorded about `tallyho/store/jsonfile.py`** (by other tasks)
- rec:3a09d714 decision, open: `JsonFileStore.put_many` keeps its docstring as the one place its behaviour is described; the README only links to it.
  anchors: tallyho/store/jsonfile.py:JsonFileStore.put_many
- rec:d69b4de5 attempt, open: Adding type: ignore comments around `JsonFileStore.put_many` to quiet the checker hid a real Optional bug two callers up.
  anchors: tallyho/store/jsonfile.py:JsonFileStore.put_many
- rec:871f7db0 note, open: The repr of objects around `JsonFileStore.delete` shows up in logs, so keep it short and free of large nested data.
  anchors: tallyho/store/jsonfile.py:JsonFileStore.delete
- rec:73a48041 note, open: The repr of objects around `JsonFileStore._path` shows up in logs, so keep it short and free of large nested data.
  anchors: tallyho/store/jsonfile.py:JsonFileStore._path
- rec:0587f9d4 attempt, open: Replacing the loop in `JsonFileStore.get` with a comprehension made it shorter but much harder to step through in a debugger, so it was reverted.
  anchors: tallyho/store/jsonfile.py:JsonFileStore.get
- rec:333d9132 attempt, open: Tried calling `JsonFileStore` twice to force a refresh; the second call returned the same stale object and nothing updated.
  anchors: tallyho/store/jsonfile.py:JsonFileStore
Full text: `av expand <id>`.
