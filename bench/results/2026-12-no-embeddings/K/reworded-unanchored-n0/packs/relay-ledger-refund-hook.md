## Task
# relay-ledger-refund · relay-ledger-refund · open
Goal: Money handed back to buyers must show in the books. Add a `Ledger` method with the arguments (on, purchase id, quote) that enters the repayment of a paid purchase whose takings went in through the ledger's existing method for takings.
Workspace: /home/op/bench-work/nb-k/ws/bfp448b-relay-ledger-refund-av-1/relay-ledger-refund
Changed (0): nothing yet

## Map
- tallyho/ledger.py
  L15: class Entry:
  L24: class Ledger:
  L28: def post(self, on: date, memo: str, *legs: tuple[str, Money, Money]) -> None:
  L37: def record_sale(self, on: date, order_id: str, quote: Quote) -> None:
  L46: def balances(self) -> dict[str, Money]:
  L52: def trial_balance_ok(self) -> bool:
- tallyho/workflow.py
- tallyho/events.py
  L11: class EventBus:
  L12: def __init__(self) -> None:
  L16: def subscribe(self, event: str, handler: Handler) -> None:
  L19: def publish(self, event: str, payload: dict) -> None:
- tallyho/pricing/coupons.py
- repo map (35 files):
  .gitignore
  README.md
  pyproject.toml
  tallyho/ (25 files)
  tests/ (7 files)

## Code
- sym:10311 Ledger (tallyho/ledger.py:24-53)
  class Ledger:
- sym:10432 Workflow.pay (tallyho/workflow.py:41-44)
  def pay(self, order: Order, on: date) -> None:
- sym:10313 Ledger.record_sale (tallyho/ledger.py:37-44)
  def record_sale(self, on: date, order_id: str, quote: Quote) -> None:
- sym:10428 Workflow (tallyho/workflow.py:23-50)
  class Workflow:
- sym:10363 Quote (tallyho/pricing/quote.py:16-27)
  class Quote:
- sym:10310 Entry (tallyho/ledger.py:15-20)
  class Entry:
- sym:10429 Workflow.__init__ (tallyho/workflow.py:24-27)
  def __init__(self, ledger: Ledger, bus: EventBus | None = None, coupons: CouponBook | None = None) -> None:
- sym:10306 EventBus (tallyho/events.py:11-22)
  class EventBus:
- sym:10350 CouponBook (tallyho/pricing/coupons.py:40-63)
  class CouponBook:
- sym:10448 test_quote_taxes_only_taxable (tests/test_pricing.py:20-24)
  def test_quote_taxes_only_taxable(order):
- sym:10436 book (tests/conftest.py:12-13)
  def book():

---
tokens: 668/800
