## Task
# relay-store-count · relay-store-count · open
Goal: Add `count(collection)` to the record store: it returns how many records a collection holds (0 for an unknown one). Every backend (MemoryStore and JsonFileStore) must support it.
Workspace: /home/op/bench-work/nb-e/ws/bfp50fc-relay-store-count-av-1/relay-store-count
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
- rec:832968a1 attempt, open: list_page never returns more than max_page_size (100) records, whatever limit asks for, and iter_records/count_records only read its first page. Counting through them stops at 100.
  anchors: tallyho/store/base.py:RecordStore.list_page
- rec:5896e017 note, open: Remember `count_records` is not thread-safe; each worker needs its own…
- rec:ae74acc7 note, open: Benchmarks for `JsonFileStore` are in a separate, manual job; the unit…

## Code
- sym:3259 JsonFileStore (tallyho/store/jsonfile.py:14-72)
- sym:3269 MemoryStore (tallyho/store/memory.py:12-46)
  class MemoryStore(RecordStore):
- sym:3276 count_records (tallyho/store/scan.py:23-24)
- sym:3265 JsonFileStore.put_many (tallyho/store/jsonfile.py:47-54)
- sym:3258 RecordStore.put_many (tallyho/store/base.py:39-41)
- sym:3253 RecordStore (tallyho/store/base.py:17-41)
  class RecordStore(ABC):
- sym:3275 iter_records (tallyho/store/scan.py:10-20)
- sym:3271 MemoryStore.put (tallyho/store/memory.py:18-26)
- sym:3263 JsonFileStore._save (tallyho/store/jsonfile.py:32-37)

---
tokens: 699/800
omitted 130 lower-ranked items (expand an id for detail):
- rec:228fcc1b attempt, open: Tried calling `JsonFileStore` twice to force a refresh; the second cal…
- rec:7c7d8531 attempt, open: Replacing the loop in `JsonFileStore` with a comprehension made it sho…
- rec:c4a15553 attempt, open: Adding type: ignore comments around `JsonFileStore` to quiet the check…
- rec:aa79a854 decision, open: `JsonFileStore` keeps its docstring as the one place its behaviour is…
- rec:48a3a600 note, open: `MemoryStore` is on the hot path of the nightly batch job; profile bef…
- … and 125 more
