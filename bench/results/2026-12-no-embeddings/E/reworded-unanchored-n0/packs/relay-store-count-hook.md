## Task
# relay-store-count · relay-store-count · open
Goal: Give the persistence layer's abstract interface a method that tells how many entries a collection holds (0 for an unknown collection). Every implementation (the in-RAM one and the on-disk one) must support it.
Workspace: /home/op/bench-work/nb-e/ws/bfp66f5-relay-store-count-av-1/relay-store-count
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
- rec:c73ab96b decision, open: Errors about customer data must not echo the rejected value: they are logged and sent to support. Say what is wrong ("invalid region"), set field=, never include the value.
- rec:3a8ed7c0 attempt, open: list_page never returns more than max_page_size (100) records, whateve…
- rec:74f31960 attempt, open: CouponBook stores codes as code.upper() and get() looks them up with c…
- rec:9ee1fa34 attempt, open: Taxing each line separately (taxes.tax per line) and rounding per line…

## Code
- sym:11558 RecordStore.put_many (tallyho/store/base.py:39-41)
  def put_many(self, collection: str, records: list[dict]) -> None:
- sym:11565 JsonFileStore.put_many (tallyho/store/jsonfile.py:47-54)
- sym:11559 JsonFileStore (tallyho/store/jsonfile.py:14-72)
  class JsonFileStore(RecordStore):
- sym:11553 RecordStore (tallyho/store/base.py:17-41)
- sym:11569 MemoryStore (tallyho/store/memory.py:12-46)
- sym:11576 count_records (tallyho/store/scan.py:23-24)
- sym:11571 MemoryStore.put (tallyho/store/memory.py:18-26)
- sym:11575 iter_records (tallyho/store/scan.py:10-20)
- sym:11518 Discount.amount_off (tallyho/pricing/discounts.py:22-23)

---
tokens: 702/800
omitted 14 lower-ranked items (expand an id for detail):
- rec:1c269d2b attempt, open: Splitting Money by multiplying with 1/n (total.times(Decimal(1) / n))…
- rec:64768e9b attempt, open: Currencies have different minor units (JPY 0 decimals, KWD 3). A fixed…
- rec:d5f84f71 decision, open: Order ids are "o" plus a six-digit zero-padded sequence (o000001, o000…
- rec:aeeb525c decision, open: Event payloads carry money as integer minor units plus the currency co…
- rec:0841dc24 decision, open: A refund is booked as the exact reverse of the sale: the same three ac…
- … and 9 more
