## Task
# relay-watch-events · relay-watch-events · open
Goal: The support page shows what happens to orders. Add `Workflow.watch(handler)`: from then on, `handler(event, payload)` is called for every event the workflow's bus publishes: `order.placed`, `order.paid`, and any other event, including ones published on the bus directly. Handlers subscribed to a single event keep working.
Workspace: /tmp/v2home/bench-work/ws/bfp599f-relay-watch-events-av-1/relay-watch-events
Changed (0): nothing yet

## Map
- repo map (35 files):
  .gitignore
  README.md
  pyproject.toml
  tallyho/ (25 files)
    __init__.py
    cli.py
    config.py
    errors.py
    events.py
    ledger.py
    models.py
    money.py
    … +7 more
  tests/ (7 files)
    conftest.py
    test_models.py
    test_money.py
    test_pricing.py
    test_report.py
    test_store.py
    test_text.py

## Code
- sym:1424 EventBus (tallyho/events.py:11-27)
  class EventBus:
- sym:1427 EventBus.subscribe_all (tallyho/events.py:20-22)
  def subscribe_all(self, handler: Handler) -> None:
- sym:1428 EventBus.publish (tallyho/events.py:24-27)
  def publish(self, event: str, payload: dict) -> None:
- sym:1550 Workflow (tallyho/workflow.py:23-50)
  class Workflow:
- sym:1425 EventBus.__init__ (tallyho/events.py:12-15)
  def __init__(self) -> None:
- sym:1426 EventBus.subscribe (tallyho/events.py:17-18)
  def subscribe(self, event: str, handler: Handler) -> None:
- sym:1551 Workflow.__init__ (tallyho/workflow.py:24-27)
  def __init__(self, ledger: Ledger, bus: EventBus | None = None, coupons: CouponBook | None = None) -> None:
- sym:1549 _ALLOWED (tallyho/workflow.py:14-20)
  _ALLOWED = {
- sym:1473 CouponBook.get (tallyho/pricing/coupons.py:49-50)
  def get(self, code: str) -> Coupon | None:
- sym:1514 RecordStore.get (tallyho/store/base.py:28-29)
  def get(self, collection: str, record_id: str) -> dict:
- sym:1525 JsonFileStore.get (tallyho/store/jsonfile.py:56-60)
  def get(self, collection: str, record_id: str) -> dict:
- sym:1531 MemoryStore.get (tallyho/store/memory.py:28-32)
  def get(self, collection: str, record_id: str) -> dict:

---
tokens: 649/800
