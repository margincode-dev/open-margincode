# tallyho/store/base.py

**av: recorded about `tallyho/store/base.py`** (by other tasks)
- rec:f173d6b2 note, open: Remember `RecordStore.put_many` is not thread-safe; each worker needs its own instance or an external lock.
  anchors: tallyho/store/base.py:RecordStore.put_many
- rec:d1db49fd note, open: Benchmarks for `RecordStore.put_many` are in a separate, manual job; the unit tests must not depend on timing.
  anchors: tallyho/store/base.py:RecordStore.put_many
- rec:54faf2ee decision, open: New optional parameters of `RecordStore.put_many` are keyword-only (after *), so call sites stay readable when options are added.
  anchors: tallyho/store/base.py:RecordStore.put_many
- rec:9af993ff attempt, open: Adding type: ignore comments around `RecordStore.put_many` to quiet the checker hid a real Optional bug two callers up.
  anchors: tallyho/store/base.py:RecordStore.put_many
- rec:66271dc2 attempt, open: Tried calling `RecordStore.put` twice to force a refresh; the second call returned the same stale object and nothing updated.
  anchors: tallyho/store/base.py:RecordStore.put
- rec:3b6ca85d attempt, open: Wrapping `RecordStore` in a bare try/except with a retry loop hid the real error and made the suite hang on the second pass.
  anchors: tallyho/store/base.py:RecordStore
Full text: `av expand <id>`.
Check them against the code; correct wrong ones with `av record --supersedes <id>`.
# tallyho/store/memory.py

**av: recorded about `tallyho/store/memory.py`** (by other tasks)
- rec:0d5179d0 decision, open: Constants that `MemoryStore.list_page` depends on live at the top of its module in UPPER_CASE, not as magic numbers inline.
  anchors: tallyho/store/memory.py:MemoryStore.list_page
- rec:1c412a3d decision, open: Constants that `MemoryStore.__init__` depends on live at the top of its module in UPPER_CASE, not as magic numbers inline.
  anchors: tallyho/store/memory.py:MemoryStore.__init__
- rec:6147cd85 decision, open: `MemoryStore.list_page` keeps its docstring as the one place its behaviour is described; the README only links to it.
  anchors: tallyho/store/memory.py:MemoryStore.list_page
- rec:61b30dc3 attempt, open: Caching what `MemoryStore.list_page` returns in a module-level dict broke tests that expect a fresh value per case.
  anchors: tallyho/store/memory.py:MemoryStore.list_page
- rec:03384147 note, open: `MemoryStore.put` is on the hot path of the nightly batch job; profile before adding work to it.
  anchors: tallyho/store/memory.py:MemoryStore.put
- rec:14b8de3f note, open: Remember `MemoryStore.list_page` is not thread-safe; each worker needs its own instance or an external lock.
  anchors: tallyho/store/memory.py:MemoryStore.list_page
- rec:d35bb3a4 decision, open: Type hints on `MemoryStore.__init__` use the built-in generics (list[str], dict[str, int]), not the typing aliases.
  anchors: tallyho/store/memory.py:MemoryStore.__init__
Full text: `av expand <id>`.
# tallyho/store/jsonfile.py

**av: recorded about `tallyho/store/jsonfile.py`** (by other tasks)
- rec:69759386 decision, open: `JsonFileStore.put_many` keeps its docstring as the one place its behaviour is described; the README only links to it.
  anchors: tallyho/store/jsonfile.py:JsonFileStore.put_many
- rec:8ef5b39b decision, open: Constants that `JsonFileStore.delete` depends on live at the top of its module in UPPER_CASE, not as magic numbers inline.
  anchors: tallyho/store/jsonfile.py:JsonFileStore.delete
- rec:8cb7cc5c attempt, open: Adding type: ignore comments around `JsonFileStore.put_many` to quiet the checker hid a real Optional bug two callers up.
  anchors: tallyho/store/jsonfile.py:JsonFileStore.put_many
- rec:f2c99ad8 decision, open: Constants that `JsonFileStore.list_page` depends on live at the top of its module in UPPER_CASE, not as magic numbers inline.
  anchors: tallyho/store/jsonfile.py:JsonFileStore.list_page
- rec:018c098a note, open: The repr of objects around `JsonFileStore.delete` shows up in logs, so keep it short and free of large nested data.
  anchors: tallyho/store/jsonfile.py:JsonFileStore.delete
- rec:0709f8c9 note, open: The repr of objects around `JsonFileStore._path` shows up in logs, so keep it short and free of large nested data.
  anchors: tallyho/store/jsonfile.py:JsonFileStore._path
Full text: `av expand <id>`.
