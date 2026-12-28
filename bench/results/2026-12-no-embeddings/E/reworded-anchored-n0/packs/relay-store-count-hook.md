## Task
# relay-store-count · relay-store-count · open
Goal: Give the persistence layer's abstract interface a method that tells how many entries a collection holds (0 for an unknown collection). Every implementation (the in-RAM one and the on-disk one) must support it.
Workspace: /home/op/bench-work/nb-e/ws/bfp5e2c-relay-store-count-av-1/relay-store-count
Changed (0): nothing yet

## Map
- repo map (35 files):
  .gitignore
  README.md
  pyproject.toml
  tallyho/ (25 files)
  tests/ (7 files)

## Decisions & dead ends
Claims by earlier agents: check against the code; correct wrong ones with `av record --supersedes rec:…`
- rec:eb9883a2 decision, open: Errors about customer data must not echo the rejected value: they are logged and sent to support. Say what is wrong ("invalid region"), set field=, never include the value.
  anchors: tallyho/validate.py:check_region
- rec:03aed503 attempt, open: list_page never returns more than max_page_size (100) records, whateve…
- rec:0cb816b5 attempt, open: CouponBook stores codes as code.upper() and get() looks them up with c…
- rec:a51406cd attempt, open: Splitting Money by multiplying with 1/n (total.times(Decimal(1) / n))…

## Code
- sym:8238 RecordStore.put_many (tallyho/store/base.py:39-41)
- sym:8245 JsonFileStore.put_many (tallyho/store/jsonfile.py:47-54)
- sym:8239 JsonFileStore (tallyho/store/jsonfile.py:14-72)
  class JsonFileStore(RecordStore):
- sym:8233 RecordStore (tallyho/store/base.py:17-41)
  class RecordStore(ABC):
- sym:8249 MemoryStore (tallyho/store/memory.py:12-46)
- sym:8256 count_records (tallyho/store/scan.py:23-24)
- sym:8251 MemoryStore.put (tallyho/store/memory.py:18-26)
- sym:8255 iter_records (tallyho/store/scan.py:10-20)
- sym:8198 Discount.amount_off (tallyho/pricing/discounts.py:22-23)

---
tokens: 697/800
omitted 14 lower-ranked items (expand an id for detail):
- rec:a2683abc attempt, open: Taxing each line separately (taxes.tax per line) and rounding per line…
- rec:5605a4e5 attempt, open: Currencies have different minor units (JPY 0 decimals, KWD 3). A fixed…
- rec:b95db41c decision, open: Order ids are "o" plus a six-digit zero-padded sequence (o000001, o000…
- rec:eab2cf5d decision, open: Event payloads carry money as integer minor units plus the currency co…
- rec:f38ca55b decision, open: A refund is booked as the exact reverse of the sale: the same three ac…
- … and 9 more
