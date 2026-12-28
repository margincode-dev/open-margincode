## Task
# relay-store-count · relay-store-count · open
Goal: Add `count(collection)` to the record store: it returns how many records a collection holds (0 for an unknown one). Every backend (MemoryStore and JsonFileStore) must support it.
Workspace: /home/op/bench-work/nb-k/ws/bfp3817-relay-store-count-av-1/relay-store-count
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
- rec:f52b052a decision, open: `JsonFileStore.put_many` keeps its docstring as the one place its behaviour is described; the README only links to it.
  anchors: tallyho/store/jsonfile.py:JsonFileStore.put_many
- rec:122fa7cc attempt, open: Adding type: ignore comments around `JsonFileStore.put_many` to quiet…
- rec:d3408068 attempt, open: Tried calling `JsonFileStore` twice to force a refresh; the second call returned the same stale object and nothing updated.
  anchors: tallyho/store/jsonfile.py:JsonFileStore

## Code
- sym:6579 JsonFileStore (tallyho/store/jsonfile.py:14-72)
- sym:6589 MemoryStore (tallyho/store/memory.py:12-46)
- sym:6573 RecordStore (tallyho/store/base.py:17-41)
- sym:6596 count_records (tallyho/store/scan.py:23-24)
- sym:6595 iter_records (tallyho/store/scan.py:10-20)
- sym:6585 JsonFileStore.put_many (tallyho/store/jsonfile.py:47-54)
- sym:6578 RecordStore.put_many (tallyho/store/base.py:39-41)
- sym:6475 _repo (tallyho/cli.py:15-17)
- sym:6634 store (tests/test_store.py:8-9)
- sym:6478 main (tallyho/cli.py:31-42)

---
tokens: 699/800
omitted 116 lower-ranked items (expand an id for detail):
- rec:d7190789 attempt, open: Replacing the loop in `JsonFileStore` with a comprehension made it sho…
- rec:e6482da6 attempt, open: Adding type: ignore comments around `JsonFileStore` to quiet the check…
- rec:aa758b18 decision, open: `JsonFileStore` keeps its docstring as the one place its behaviour is…
- rec:748e433e note, open: `MemoryStore` is on the hot path of the nightly batch job; profile bef…
- rec:52c92dda note, open: Benchmarks for `JsonFileStore` are in a separate, manual job; the unit…
- … and 111 more
