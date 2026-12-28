## Task
# relay-bus-count · relay-bus-count · open
Goal: The ops page needs to know how often each event has fired since the shop started. Add `EventBus.count(event)`: how many times `event` has been published on this bus, 0 if never.
Workspace: /srv/bench-work/ws/bfp7d28-relay-bus-count-av-1/relay-bus-count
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
- sym:714 Workflow.__init__ (tallyho/workflow.py:24-27)
  def __init__(self, ledger: Ledger, bus: EventBus | None = None, coupons: CouponBook | None = None) -> None:
- sym:591 EventBus (tallyho/events.py:14-25)
  class EventBus:
- sym:713 Workflow (tallyho/workflow.py:23-50)
  class Workflow:
- sym:593 EventBus.subscribe (tallyho/events.py:19-20)
  def subscribe(self, event: str, handler: Handler) -> None:
- sym:594 EventBus.publish (tallyho/events.py:22-25)
  def publish(self, event: str, payload: dict) -> None:
- sym:592 EventBus.__init__ (tallyho/events.py:15-17)
  def __init__(self) -> None:
- sym:582 load_config (tallyho/config.py:23-47)
  def load_config(path: str | Path) -> Config:
- sym:682 JsonFileStore (tallyho/store/jsonfile.py:14-72)
  class JsonFileStore(RecordStore):
- sym:596 Ledger (tallyho/ledger.py:24-53)
  class Ledger:
- sym:635 CouponBook (tallyho/pricing/coupons.py:40-63)
  class CouponBook:

---
tokens: 517/800
