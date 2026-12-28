## Task
# relay-ledger-refund · relay-ledger-refund · open
Goal: Money handed back to buyers must show in the books. Add a `Ledger` method with the arguments (on, purchase id, quote) that enters the repayment of a paid purchase whose takings went in through the ledger's existing method for takings.
Workspace: /home/op/bench-work/nb-k/ws/bfp3c4a-relay-ledger-refund-av-1/relay-ledger-refund
Changed (0): nothing yet

## Map
- tallyho/ledger.py
- tallyho/workflow.py
- tallyho/events.py
- tallyho/pricing/coupons.py
- repo map (35 files):
  .gitignore
  README.md
  pyproject.toml
  tallyho/ (25 files)
  tests/ (7 files)

## Decisions & dead ends
Claims by earlier agents: check against the code; correct wrong ones with `av record --supersedes rec:…`
- rec:d451feca attempt, open: CouponBook stores codes as code.upper() and get() looks them up with code.strip().upper(). Indexing _by_code with the code as typed misses ' save10 ' or 'save10'.
  anchors: tallyho/pricing/coupons.py:CouponBook
  Staff type codes in any case with stray spaces. Any new lookup or removal must normalize exactly as get() does.
- rec:aed102e8 decision, open: A refund is booked as the exact reverse of the sale: the same three ac…

## Code
- sym:6991 Ledger (tallyho/ledger.py:24-53)
  class Ledger:
- sym:7112 Workflow.pay (tallyho/workflow.py:41-44)
  def pay(self, order: Order, on: date) -> None:
- sym:6993 Ledger.record_sale (tallyho/ledger.py:37-44)
  def record_sale(self, on: date, order_id: str, quote: Quote) -> None:
- sym:7108 Workflow (tallyho/workflow.py:23-50)
  class Workflow:
- sym:7043 Quote (tallyho/pricing/quote.py:16-27)
  class Quote:
- sym:6990 Entry (tallyho/ledger.py:15-20)
  class Entry:
- sym:7109 Workflow.__init__ (tallyho/workflow.py:24-27)
  def __init__(self, ledger: Ledger, bus: EventBus | None = None, coupons: CouponBook | None = None) -> None:
- sym:6986 EventBus (tallyho/events.py:11-22)
  class EventBus:
- sym:7030 CouponBook (tallyho/pricing/coupons.py:40-63)
  class CouponBook:
- sym:7128 test_quote_taxes_only_taxable (tests/test_pricing.py:20-24)
  def test_quote_taxes_only_taxable(order):
- sym:7116 book (tests/conftest.py:12-13)
  def book():

---
tokens: 666/800
