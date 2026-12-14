## Task
# relay-store-count · relay-store-count · open
Goal: Add `count(collection)` to the record store: it returns how many records a collection holds (0 for an unknown one). Every backend (MemoryStore and JsonFileStore) must support it.
Workspace: /home/op/bench-work/nb-e/ws/bfp59a9-relay-store-count-av-1/relay-store-count
Changed (0): nothing yet

## Map
- tallyho/store/jsonfile.py
- tallyho/store/memory.py
- tallyho/cli.py
- tallyho/store/base.py
- tests/test_store.py
- tallyho/config.py
- tallyho/repository.py
- tallyho/store/scan.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)

## Decisions & dead ends
Claims by earlier agents: check against the code; correct wrong ones with `av record --supersedes rec:…`
- rec:1af6f89c attempt, open: list_page never returns more than max_page_size (100) records, whatever limit asks for, and iter_records/count_records only read its first page. Counting through them stops at 100.
- rec:7fe34b9e note, open: Remember `count_records` is not thread-safe; each worker needs its own instance or an external lock.
  anchors: tallyho/store/scan.py:count_records
- rec:910557ef attempt, open: Adding type: ignore comments around `JsonFileStore` to quiet the check…

## Code
- sym:6579 JsonFileStore (tallyho/store/jsonfile.py:14-72)
- sym:6589 MemoryStore (tallyho/store/memory.py:12-46)
- sym:6596 count_records (tallyho/store/scan.py:23-24)
- sym:6585 JsonFileStore.put_many (tallyho/store/jsonfile.py:47-54)
- sym:6578 RecordStore.put_many (tallyho/store/base.py:39-41)
- sym:6573 RecordStore (tallyho/store/base.py:17-41)
  class RecordStore(ABC):
- sym:6595 iter_records (tallyho/store/scan.py:10-20)
- sym:6591 MemoryStore.put (tallyho/store/memory.py:18-26)
- sym:6583 JsonFileStore._save (tallyho/store/jsonfile.py:32-37)

---
tokens: 701/800
omitted 129 lower-ranked items (expand an id for detail):
- rec:3aaac7f9 note, open: Benchmarks for `JsonFileStore` are in a separate, manual job; the unit…
- rec:a5f7bafd attempt, open: Tried calling `JsonFileStore` twice to force a refresh; the second cal…
- rec:f33f9ccf attempt, open: Replacing the loop in `JsonFileStore` with a comprehension made it sho…
- rec:848fbe6c decision, open: `JsonFileStore` keeps its docstring as the one place its behaviour is…
- rec:eb49f5bf note, open: `MemoryStore` is on the hot path of the nightly batch job; profile bef…
- … and 124 more
