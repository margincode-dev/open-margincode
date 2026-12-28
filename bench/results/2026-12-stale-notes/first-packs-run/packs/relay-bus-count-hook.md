## Task
# relay-bus-count · relay-bus-count · open
Goal: The ops page needs to know how often each event has fired since the shop started. Add `EventBus.count(event)`: how many times `event` has been published on this bus, 0 if never.
Workspace: /srv/bench-work/ws/bfp4268-relay-bus-count-av-1/relay-bus-count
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
- rec:3d13d90c attempt, open: list_page never returns more than max_page_size (100) records, whatever limit asks for, and iter_records/count_records only read its first page. Counting through them stops at 100.
  anchors: tallyho/store/base.py:RecordStore.list_page
- rec:83840dc6 decision, open: EventBus.history keeps every (event, payload) ever published on the bu… (changed since recorded)
- rec:3f79ebea attempt, open: CouponBook stores codes as code.upper() and get() looks them up with c…
- rec:3b8d029b decision, open: Event payloads carry money as integer minor units plus the currency co…

## Code
- sym:15 EventBus (tallyho/events.py:14-25)
  class EventBus:
- sym:18 EventBus.publish (tallyho/events.py:22-25)
- sym:17 EventBus.subscribe (tallyho/events.py:19-20)
- sym:16 EventBus.__init__ (tallyho/events.py:15-17)
  def __init__(self) -> None:
- sym:138 Workflow.__init__ (tallyho/workflow.py:24-27)
- sym:137 Workflow (tallyho/workflow.py:23-50)
  class Workflow:
- sym:14 HISTORY_SIZE (tallyho/events.py:11-11)
- sym:99 Page (tallyho/store/base.py:10-14)
  class Page:
- sym:6 load_config (tallyho/config.py:23-47)
- sym:104 RecordStore.list_page (tallyho/store/base.py:36-37)

---
tokens: 707/800
omitted 16 lower-ranked items (expand an id for detail):
- rec:0a023714 attempt, open: Splitting Money by multiplying with 1/n (total.times(Decimal(1) / n))…
- rec:0707d525 attempt, open: Taxing each line separately (taxes.tax per line) and rounding per line…
- rec:a6541ea5 attempt, open: Currencies have different minor units (JPY 0 decimals, KWD 3). A fixed…
- rec:f1b72190 decision, open: Order ids are "o" plus a six-digit zero-padded sequence (o000001, o000…
- rec:4253419a decision, open: Product slugs are the slugified SKU and name together: MUG-1 "Blue mug…
- … and 11 more
