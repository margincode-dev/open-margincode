# tallyho/repository.py

**av: recorded about `tallyho/repository.py`** (by other tasks)
- rec:789d7c54 decision, open: Order ids are "o" plus a six-digit zero-padded sequence (o000001, o000002, ...): the store lists records in id order, so padded sequence ids keep listings chronological. No UUIDs.
  anchors: tallyho/repository.py:Repository
Full text: `av expand <id>`.
Check them against the code; correct wrong ones with `av record --supersedes <id>`.
# tallyho/store/base.py

**av: recorded about `tallyho/store/base.py`** (by other tasks)
- rec:5ea7e178 attempt, open: list_page never returns more than max_page_size (100) records, whatever limit asks for, and iter_records/count_records only read its first page. Counting through them stops at 100.
  anchors: tallyho/store/base.py:RecordStore.list_page
- rec:c72dd561 decision, open: RecordStore.delete ignores an id that is not stored, in every backend (MemoryStore, JsonFileStore), like dict.pop(key, None). Delete without looking first; no try/except needed. (changed since recorded)
  anchors: tallyho/store/base.py:RecordStore.delete
Full text: `av expand <id>`.
