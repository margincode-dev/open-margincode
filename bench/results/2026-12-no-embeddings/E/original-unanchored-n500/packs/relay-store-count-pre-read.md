# tallyho/store/base.py

**av: recorded about `tallyho/store/base.py`** (by other tasks)
- rec:401c78b5 note, open: Remember `RecordStore.put_many` is not thread-safe; each worker needs its own instance or an external lock.
  anchors: tallyho/store/base.py:RecordStore.put_many
- rec:005810c9 note, open: Benchmarks for `RecordStore.put_many` are in a separate, manual job; the unit tests must not depend on timing.
  anchors: tallyho/store/base.py:RecordStore.put_many
- rec:51afe238 decision, open: Constants that `RecordStore.put_many` depends on live at the top of its module in UPPER_CASE, not as magic numbers inline.
  anchors: tallyho/store/base.py:RecordStore.put_many
- rec:964345fb decision, open: New optional parameters of `RecordStore.put_many` are keyword-only (after *), so call sites stay readable when options are added.
  anchors: tallyho/store/base.py:RecordStore.put_many
- rec:9c59e01f note, open: Remember `RecordStore.put` is not thread-safe; each worker needs its own instance or an external lock.
  anchors: tallyho/store/base.py:RecordStore.put
- rec:7da488b9 decision, open: New optional parameters of `RecordStore` are keyword-only (after *), so call sites stay readable when options are added.
  anchors: tallyho/store/base.py:RecordStore
- rec:006ac519 attempt, open: Adding type: ignore comments around `RecordStore.put_many` to quiet the checker hid a real Optional bug two callers up.
  anchors: tallyho/store/base.py:RecordStore.put_many
Full text: `av expand <id>`.
Check them against the code; correct wrong ones with `av record --supersedes <id>`.
# tallyho/store/memory.py

**av: recorded about `tallyho/store/memory.py`** (by other tasks)
- rec:81df8ebf note, open: Remember `MemoryStore.__init__` is not thread-safe; each worker needs its own instance or an external lock.
  anchors: tallyho/store/memory.py:MemoryStore.__init__
- rec:c77bc380 note, open: Remember `MemoryStore.list_page` is not thread-safe; each worker needs its own instance or an external lock.
  anchors: tallyho/store/memory.py:MemoryStore.list_page
- rec:bbaf41f3 decision, open: `MemoryStore.list_page` keeps its docstring as the one place its behaviour is described; the README only links to it.
  anchors: tallyho/store/memory.py:MemoryStore.list_page
- rec:207e7973 note, open: `MemoryStore.put` is on the hot path of the nightly batch job; profile before adding work to it.
  anchors: tallyho/store/memory.py:MemoryStore.put
- rec:988cf074 decision, open: Constants that `MemoryStore.__init__` depends on live at the top of its module in UPPER_CASE, not as magic numbers inline.
  anchors: tallyho/store/memory.py:MemoryStore.__init__
- rec:1420b8c1 decision, open: Constants that `MemoryStore.list_page` depends on live at the top of its module in UPPER_CASE, not as magic numbers inline.
  anchors: tallyho/store/memory.py:MemoryStore.list_page
- rec:a63dd5ca note, open: `MemoryStore.delete` reads files as UTF-8 explicitly; the platform default encoding differs on the Windows build agents.
  anchors: tallyho/store/memory.py:MemoryStore.delete
Full text: `av expand <id>`.
# tallyho/store/jsonfile.py

**av: recorded about `tallyho/store/jsonfile.py`** (by other tasks)
- rec:7ef5a9e9 decision, open: `JsonFileStore.put_many` keeps its docstring as the one place its behaviour is described; the README only links to it.
  anchors: tallyho/store/jsonfile.py:JsonFileStore.put_many
- rec:7bd3feab attempt, open: Adding type: ignore comments around `JsonFileStore.put_many` to quiet the checker hid a real Optional bug two callers up.
  anchors: tallyho/store/jsonfile.py:JsonFileStore.put_many
- rec:72f70c12 decision, open: `JsonFileStore._save` keeps its docstring as the one place its behaviour is described; the README only links to it.
  anchors: tallyho/store/jsonfile.py:JsonFileStore._save
- rec:3aaac7f9 note, open: Benchmarks for `JsonFileStore` are in a separate, manual job; the unit tests must not depend on timing.
  anchors: tallyho/store/jsonfile.py:JsonFileStore
- rec:5e4595bb decision, open: `JsonFileStore.put` keeps its docstring as the one place its behaviour is described; the README only links to it.
  anchors: tallyho/store/jsonfile.py:JsonFileStore.put
- rec:17cf89c4 note, open: Benchmarks for `JsonFileStore.__init__` are in a separate, manual job; the unit tests must not depend on timing.
  anchors: tallyho/store/jsonfile.py:JsonFileStore.__init__
Full text: `av expand <id>`.
