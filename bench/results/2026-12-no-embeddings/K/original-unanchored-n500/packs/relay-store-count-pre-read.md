# tallyho/store/base.py

**av: recorded about `tallyho/store/base.py`** (by other tasks)
- rec:6ccf5588 note, open: `RecordStore` reads files as UTF-8 explicitly; the platform default encoding differs on the Windows build agents.
  anchors: tallyho/store/base.py:RecordStore
- rec:5f32f7f6 note, open: `RecordStore.get` reads files as UTF-8 explicitly; the platform default encoding differs on the Windows build agents.
  anchors: tallyho/store/base.py:RecordStore.get
- rec:2acb762e attempt, open: Caching what `RecordStore` returns in a module-level dict broke tests that expect a fresh value per case.
  anchors: tallyho/store/base.py:RecordStore
- rec:ffd4b2ca attempt, open: Caching what `RecordStore.list_page` returns in a module-level dict broke tests that expect a fresh value per case.
  anchors: tallyho/store/base.py:RecordStore.list_page
- rec:54ca6bcb note, open: Remember `RecordStore.put_many` is not thread-safe; each worker needs its own instance or an external lock.
  anchors: tallyho/store/base.py:RecordStore.put_many
- rec:cc7142ee note, open: Benchmarks for `RecordStore.put_many` are in a separate, manual job; the unit tests must not depend on timing.
  anchors: tallyho/store/base.py:RecordStore.put_many
- rec:ad5920ea attempt, open: Adding type: ignore comments around `RecordStore.put_many` to quiet the checker hid a real Optional bug two callers up.
  anchors: tallyho/store/base.py:RecordStore.put_many
Full text: `av expand <id>`.
Check them against the code; correct wrong ones with `av record --supersedes <id>`.
# tallyho/store/memory.py

**av: recorded about `tallyho/store/memory.py`** (by other tasks)
- rec:47f722dd note, open: `MemoryStore.delete` reads files as UTF-8 explicitly; the platform default encoding differs on the Windows build agents.
  anchors: tallyho/store/memory.py:MemoryStore.delete
- rec:cda28abd note, open: `MemoryStore.list_page` reads files as UTF-8 explicitly; the platform default encoding differs on the Windows build agents.
  anchors: tallyho/store/memory.py:MemoryStore.list_page
- rec:16f8c9f7 attempt, open: Caching what `MemoryStore.delete` returns in a module-level dict broke tests that expect a fresh value per case.
  anchors: tallyho/store/memory.py:MemoryStore.delete
- rec:5e36a49a attempt, open: Caching what `MemoryStore.list_page` returns in a module-level dict broke tests that expect a fresh value per case.
  anchors: tallyho/store/memory.py:MemoryStore.list_page
- rec:cbc149e6 note, open: Remember `MemoryStore.__init__` is not thread-safe; each worker needs its own instance or an external lock.
  anchors: tallyho/store/memory.py:MemoryStore.__init__
- rec:25837345 note, open: Remember `MemoryStore.list_page` is not thread-safe; each worker needs its own instance or an external lock.
  anchors: tallyho/store/memory.py:MemoryStore.list_page
- rec:92e48edb decision, open: Tests for `MemoryStore.__init__` build their inputs with small factory helpers in conftest, not shared module-level objects.
  anchors: tallyho/store/memory.py:MemoryStore.__init__
Full text: `av expand <id>`.
# tallyho/store/jsonfile.py

**av: recorded about `tallyho/store/jsonfile.py`** (by other tasks)
- rec:30938133 attempt, open: Caching what `JsonFileStore._path` returns in a module-level dict broke tests that expect a fresh value per case.
  anchors: tallyho/store/jsonfile.py:JsonFileStore._path
- rec:122fa7cc attempt, open: Adding type: ignore comments around `JsonFileStore.put_many` to quiet the checker hid a real Optional bug two callers up.
  anchors: tallyho/store/jsonfile.py:JsonFileStore.put_many
- rec:11524f20 note, open: `JsonFileStore._load` reads files as UTF-8 explicitly; the platform default encoding differs on the Windows build agents.
  anchors: tallyho/store/jsonfile.py:JsonFileStore._load
- rec:22dffd02 note, open: `JsonFileStore.put` reads files as UTF-8 explicitly; the platform default encoding differs on the Windows build agents.
  anchors: tallyho/store/jsonfile.py:JsonFileStore.put
- rec:692fc288 note, open: `JsonFileStore.list_page` reads files as UTF-8 explicitly; the platform default encoding differs on the Windows build agents.
  anchors: tallyho/store/jsonfile.py:JsonFileStore.list_page
- rec:f76e3c72 note, open: Remember `JsonFileStore._path` is not thread-safe; each worker needs its own instance or an external lock.
  anchors: tallyho/store/jsonfile.py:JsonFileStore._path
- rec:aa758b18 decision, open: `JsonFileStore` keeps its docstring as the one place its behaviour is described; the README only links to it.
  anchors: tallyho/store/jsonfile.py:JsonFileStore
Full text: `av expand <id>`.
