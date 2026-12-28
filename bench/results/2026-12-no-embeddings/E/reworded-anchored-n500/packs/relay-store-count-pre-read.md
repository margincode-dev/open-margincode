# tallyho/store/base.py

**av: recorded about `tallyho/store/base.py`** (by other tasks)
- rec:9e5db30b note, open: Benchmarks for `RecordStore.put_many` are in a separate, manual job; the unit tests must not depend on timing.
  anchors: tallyho/store/base.py:RecordStore.put_many
- rec:6742ed90 decision, open: New optional parameters of `RecordStore.put_many` are keyword-only (after *), so call sites stay readable when options are added.
  anchors: tallyho/store/base.py:RecordStore.put_many
- rec:db9388e5 attempt, open: Adding type: ignore comments around `RecordStore.put_many` to quiet the checker hid a real Optional bug two callers up.
  anchors: tallyho/store/base.py:RecordStore.put_many
- rec:8f926dfb attempt, open: list_page never returns more than max_page_size (100) records, whatever limit asks for, and iter_records/count_records only read its first page. Counting through them stops at 100.
  anchors: tallyho/store/base.py:RecordStore.list_page
- rec:271f77a6 attempt, open: Tried calling `RecordStore.put` twice to force a refresh; the second call returned the same stale object and nothing updated.
  anchors: tallyho/store/base.py:RecordStore.put
- rec:5f322a94 note, open: Deprecation warnings from `RecordStore.put_many` are turned into errors in CI (filterwarnings = error), so fix them when they appear.
  anchors: tallyho/store/base.py:RecordStore.put_many
Full text: `av expand <id>`.
Check them against the code; correct wrong ones with `av record --supersedes <id>`.
# tallyho/store/memory.py

**av: recorded about `tallyho/store/memory.py`** (by other tasks)
- rec:3cdb484a decision, open: Constants that `MemoryStore.list_page` depends on live at the top of its module in UPPER_CASE, not as magic numbers inline.
  anchors: tallyho/store/memory.py:MemoryStore.list_page
- rec:3ed849e3 decision, open: Constants that `MemoryStore.__init__` depends on live at the top of its module in UPPER_CASE, not as magic numbers inline.
  anchors: tallyho/store/memory.py:MemoryStore.__init__
- rec:83e1e71b decision, open: `MemoryStore.list_page` keeps its docstring as the one place its behaviour is described; the README only links to it.
  anchors: tallyho/store/memory.py:MemoryStore.list_page
- rec:16b6d8b3 attempt, open: Caching what `MemoryStore.list_page` returns in a module-level dict broke tests that expect a fresh value per case.
  anchors: tallyho/store/memory.py:MemoryStore.list_page
- rec:38af0bee note, open: `MemoryStore.put` is on the hot path of the nightly batch job; profile before adding work to it.
  anchors: tallyho/store/memory.py:MemoryStore.put
- rec:0f197701 note, open: Remember `MemoryStore.list_page` is not thread-safe; each worker needs its own instance or an external lock.
  anchors: tallyho/store/memory.py:MemoryStore.list_page
- rec:b683b464 decision, open: Type hints on `MemoryStore.__init__` use the built-in generics (list[str], dict[str, int]), not the typing aliases.
  anchors: tallyho/store/memory.py:MemoryStore.__init__
Full text: `av expand <id>`.
# tallyho/store/jsonfile.py

**av: recorded about `tallyho/store/jsonfile.py`** (by other tasks)
- rec:f9dd23b1 decision, open: `JsonFileStore.put_many` keeps its docstring as the one place its behaviour is described; the README only links to it.
  anchors: tallyho/store/jsonfile.py:JsonFileStore.put_many
- rec:d7580bd7 decision, open: Constants that `JsonFileStore.delete` depends on live at the top of its module in UPPER_CASE, not as magic numbers inline.
  anchors: tallyho/store/jsonfile.py:JsonFileStore.delete
- rec:56febe53 attempt, open: Adding type: ignore comments around `JsonFileStore.put_many` to quiet the checker hid a real Optional bug two callers up.
  anchors: tallyho/store/jsonfile.py:JsonFileStore.put_many
- rec:c0392864 decision, open: Constants that `JsonFileStore.list_page` depends on live at the top of its module in UPPER_CASE, not as magic numbers inline.
  anchors: tallyho/store/jsonfile.py:JsonFileStore.list_page
- rec:2dd05b2e note, open: The repr of objects around `JsonFileStore.delete` shows up in logs, so keep it short and free of large nested data.
  anchors: tallyho/store/jsonfile.py:JsonFileStore.delete
- rec:c199559f note, open: The repr of objects around `JsonFileStore._path` shows up in logs, so keep it short and free of large nested data.
  anchors: tallyho/store/jsonfile.py:JsonFileStore._path
Full text: `av expand <id>`.
