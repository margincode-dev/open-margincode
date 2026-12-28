## Task
# relay-store-count · relay-store-count · open
Goal: Add `count(collection)` to the record store: it returns how many records a collection holds (0 for an unknown one). Every backend (MemoryStore and JsonFileStore) must support it.
Workspace: /home/op/bench-work/nb-k/ws/bfp2fd6-relay-store-count-av-1/relay-store-count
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
- rec:e80d81e8 decision, open: `JsonFileStore.put_many` keeps its docstring as the one place its behaviour is described; the README only links to it.
  anchors: tallyho/store/jsonfile.py:JsonFileStore.put_many
- rec:11a7ce3b attempt, open: Adding type: ignore comments around `JsonFileStore.put_many` to quiet…
- rec:62285093 attempt, open: Adding type: ignore comments around `Repository.save_order` to quiet t…

## Code
- sym:3259 JsonFileStore (tallyho/store/jsonfile.py:14-72)
  class JsonFileStore(RecordStore):
- sym:3269 MemoryStore (tallyho/store/memory.py:12-46)
  class MemoryStore(RecordStore):
- sym:3253 RecordStore (tallyho/store/base.py:17-41)
- sym:3276 count_records (tallyho/store/scan.py:23-24)
- sym:3275 iter_records (tallyho/store/scan.py:10-20)
- sym:3265 JsonFileStore.put_many (tallyho/store/jsonfile.py:47-54)
- sym:3258 RecordStore.put_many (tallyho/store/base.py:39-41)
- sym:3155 _repo (tallyho/cli.py:15-17)
- sym:3314 store (tests/test_store.py:8-9)
- sym:3158 main (tallyho/cli.py:31-42)

---
tokens: 699/800
omitted 117 lower-ranked items (expand an id for detail):
- rec:a6176f84 attempt, open: Tried calling `JsonFileStore` twice to force a refresh; the second cal…
- rec:22bc0c9b attempt, open: Replacing the loop in `JsonFileStore` with a comprehension made it sho…
- rec:2a696f55 attempt, open: Adding type: ignore comments around `JsonFileStore` to quiet the check…
- rec:7e7fceeb decision, open: `JsonFileStore` keeps its docstring as the one place its behaviour is…
- rec:103f6aca note, open: `MemoryStore` is on the hot path of the nightly batch job; profile bef…
- … and 112 more
