# tallyho/store/base.py

**av: recorded about `tallyho/store/base.py`** (by other tasks)
- rec:cd416ce7 note, open: Remember `RecordStore.put_many` is not thread-safe; each worker needs its own instance or an external lock.
  anchors: tallyho/store/base.py:RecordStore.put_many
- rec:5b723049 note, open: Benchmarks for `RecordStore.put_many` are in a separate, manual job; the unit tests must not depend on timing.
  anchors: tallyho/store/base.py:RecordStore.put_many
- rec:a1c6dc49 decision, open: Constants that `RecordStore.put_many` depends on live at the top of its module in UPPER_CASE, not as magic numbers inline.
  anchors: tallyho/store/base.py:RecordStore.put_many
- rec:47201de2 decision, open: New optional parameters of `RecordStore.put_many` are keyword-only (after *), so call sites stay readable when options are added.
  anchors: tallyho/store/base.py:RecordStore.put_many
- rec:6e6bae57 note, open: Remember `RecordStore.put` is not thread-safe; each worker needs its own instance or an external lock.
  anchors: tallyho/store/base.py:RecordStore.put
- rec:7a5006f8 decision, open: New optional parameters of `RecordStore` are keyword-only (after *), so call sites stay readable when options are added.
  anchors: tallyho/store/base.py:RecordStore
Full text: `av expand <id>`.
Check them against the code; correct wrong ones with `av record --supersedes <id>`.
# tallyho/store/memory.py

**av: recorded about `tallyho/store/memory.py`** (by other tasks)
- rec:ae9e55d3 note, open: Remember `MemoryStore.__init__` is not thread-safe; each worker needs its own instance or an external lock.
  anchors: tallyho/store/memory.py:MemoryStore.__init__
- rec:732bbfdc note, open: Remember `MemoryStore.list_page` is not thread-safe; each worker needs its own instance or an external lock.
  anchors: tallyho/store/memory.py:MemoryStore.list_page
- rec:c1747316 decision, open: `MemoryStore.list_page` keeps its docstring as the one place its behaviour is described; the README only links to it.
  anchors: tallyho/store/memory.py:MemoryStore.list_page
- rec:53a5108f note, open: `MemoryStore.put` is on the hot path of the nightly batch job; profile before adding work to it.
  anchors: tallyho/store/memory.py:MemoryStore.put
- rec:bd174a21 decision, open: Constants that `MemoryStore.__init__` depends on live at the top of its module in UPPER_CASE, not as magic numbers inline.
  anchors: tallyho/store/memory.py:MemoryStore.__init__
- rec:05d1b165 decision, open: Constants that `MemoryStore.list_page` depends on live at the top of its module in UPPER_CASE, not as magic numbers inline.
  anchors: tallyho/store/memory.py:MemoryStore.list_page
- rec:742b7e1e note, open: `MemoryStore.delete` reads files as UTF-8 explicitly; the platform default encoding differs on the Windows build agents.
  anchors: tallyho/store/memory.py:MemoryStore.delete
Full text: `av expand <id>`.
# tallyho/store/jsonfile.py

**av: recorded about `tallyho/store/jsonfile.py`** (by other tasks)
- rec:2bf325c9 decision, open: `JsonFileStore.put_many` keeps its docstring as the one place its behaviour is described; the README only links to it.
  anchors: tallyho/store/jsonfile.py:JsonFileStore.put_many
- rec:3a2b308b attempt, open: Adding type: ignore comments around `JsonFileStore.put_many` to quiet the checker hid a real Optional bug two callers up.
  anchors: tallyho/store/jsonfile.py:JsonFileStore.put_many
- rec:b6e6b8b0 decision, open: `JsonFileStore._save` keeps its docstring as the one place its behaviour is described; the README only links to it.
  anchors: tallyho/store/jsonfile.py:JsonFileStore._save
- rec:ae74acc7 note, open: Benchmarks for `JsonFileStore` are in a separate, manual job; the unit tests must not depend on timing.
  anchors: tallyho/store/jsonfile.py:JsonFileStore
- rec:58503d8d decision, open: `JsonFileStore.put` keeps its docstring as the one place its behaviour is described; the README only links to it.
  anchors: tallyho/store/jsonfile.py:JsonFileStore.put
- rec:694083fe note, open: Benchmarks for `JsonFileStore.__init__` are in a separate, manual job; the unit tests must not depend on timing.
  anchors: tallyho/store/jsonfile.py:JsonFileStore.__init__
Full text: `av expand <id>`.
