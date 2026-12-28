# tallyho/store/base.py

**av: recorded about `tallyho/store/base.py`** (by other tasks)
- rec:fd63aaa2 attempt, open: list_page never returns more than max_page_size (100) records, whatever limit asks for, and iter_records/count_records only read its first page. Counting through them stops at 100.
  anchors: tallyho/store/base.py:RecordStore.list_page
- rec:7cbfb8c9 note, open: `RecordStore` reads files as UTF-8 explicitly; the platform default encoding differs on the Windows build agents.
  anchors: tallyho/store/base.py:RecordStore
- rec:e7267b55 note, open: `RecordStore.get` reads files as UTF-8 explicitly; the platform default encoding differs on the Windows build agents.
  anchors: tallyho/store/base.py:RecordStore.get
- rec:24cb5f4f attempt, open: Caching what `RecordStore` returns in a module-level dict broke tests that expect a fresh value per case.
  anchors: tallyho/store/base.py:RecordStore
- rec:ca80a1cf attempt, open: Caching what `RecordStore.list_page` returns in a module-level dict broke tests that expect a fresh value per case.
  anchors: tallyho/store/base.py:RecordStore.list_page
- rec:cf301f1d note, open: Remember `RecordStore.put_many` is not thread-safe; each worker needs its own instance or an external lock.
  anchors: tallyho/store/base.py:RecordStore.put_many
Full text: `av expand <id>`.
Check them against the code; correct wrong ones with `av record --supersedes <id>`.
# tallyho/store/memory.py

**av: recorded about `tallyho/store/memory.py`** (by other tasks)
- rec:d655fac8 note, open: `MemoryStore.delete` reads files as UTF-8 explicitly; the platform default encoding differs on the Windows build agents.
  anchors: tallyho/store/memory.py:MemoryStore.delete
- rec:98283ab9 note, open: `MemoryStore.list_page` reads files as UTF-8 explicitly; the platform default encoding differs on the Windows build agents.
  anchors: tallyho/store/memory.py:MemoryStore.list_page
- rec:afb253af attempt, open: Caching what `MemoryStore.delete` returns in a module-level dict broke tests that expect a fresh value per case.
  anchors: tallyho/store/memory.py:MemoryStore.delete
- rec:f0e9fa6c attempt, open: Caching what `MemoryStore.list_page` returns in a module-level dict broke tests that expect a fresh value per case.
  anchors: tallyho/store/memory.py:MemoryStore.list_page
- rec:d5798d3e note, open: Remember `MemoryStore.__init__` is not thread-safe; each worker needs its own instance or an external lock.
  anchors: tallyho/store/memory.py:MemoryStore.__init__
- rec:e6dc1b0c note, open: Remember `MemoryStore.list_page` is not thread-safe; each worker needs its own instance or an external lock.
  anchors: tallyho/store/memory.py:MemoryStore.list_page
- rec:db8816e3 decision, open: Tests for `MemoryStore.__init__` build their inputs with small factory helpers in conftest, not shared module-level objects.
  anchors: tallyho/store/memory.py:MemoryStore.__init__
Full text: `av expand <id>`.
# tallyho/store/jsonfile.py

**av: recorded about `tallyho/store/jsonfile.py`** (by other tasks)
- rec:b7d10f0e attempt, open: Caching what `JsonFileStore._path` returns in a module-level dict broke tests that expect a fresh value per case.
  anchors: tallyho/store/jsonfile.py:JsonFileStore._path
- rec:11a7ce3b attempt, open: Adding type: ignore comments around `JsonFileStore.put_many` to quiet the checker hid a real Optional bug two callers up.
  anchors: tallyho/store/jsonfile.py:JsonFileStore.put_many
- rec:21f3a19b note, open: `JsonFileStore._load` reads files as UTF-8 explicitly; the platform default encoding differs on the Windows build agents.
  anchors: tallyho/store/jsonfile.py:JsonFileStore._load
- rec:42bb1ac6 note, open: `JsonFileStore.put` reads files as UTF-8 explicitly; the platform default encoding differs on the Windows build agents.
  anchors: tallyho/store/jsonfile.py:JsonFileStore.put
- rec:09923071 note, open: `JsonFileStore.list_page` reads files as UTF-8 explicitly; the platform default encoding differs on the Windows build agents.
  anchors: tallyho/store/jsonfile.py:JsonFileStore.list_page
- rec:10e6bc59 note, open: Remember `JsonFileStore._path` is not thread-safe; each worker needs its own instance or an external lock.
  anchors: tallyho/store/jsonfile.py:JsonFileStore._path
Full text: `av expand <id>`.
