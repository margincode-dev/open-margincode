## Task
# relay-ledger-refund · relay-ledger-refund · open
Goal: Money handed back to buyers must show in the books. Add a `Ledger` method with the arguments (on, purchase id, quote) that enters the repayment of a paid purchase whose takings went in through the ledger's existing method for takings.
Workspace: /home/op/bench-work/nb-e/ws/bfp5e2c-relay-ledger-refund-av-1/relay-ledger-refund
Changed (0): nothing yet

## Map
- tallyho/ledger.py
- tallyho/workflow.py
- tallyho/events.py
- tallyho/pricing/coupons.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)

## Decisions & dead ends
Claims by earlier agents: check against the code; correct wrong ones with `av record --supersedes rec:…`
- rec:b5d499bc attempt, open: CouponBook stores codes as code.upper() and get() looks them up with code.strip().upper(). Indexing _by_code with the code as typed misses ' save10 ' or 'save10'.
  anchors: tallyho/pricing/coupons.py:CouponBook
- rec:5318907d decision, open: A refund is booked as the exact reverse of the sale: the same three ac…

## Code
- sym:6991 Ledger (tallyho/ledger.py:24-53)
  class Ledger:
- sym:6993 Ledger.record_sale (tallyho/ledger.py:37-44)
  def record_sale(self, on: date, order_id: str, quote: Quote) -> None:
- sym:6990 Entry (tallyho/ledger.py:15-20)
  class Entry:
- sym:7112 Workflow.pay (tallyho/workflow.py:41-44)
- sym:7108 Workflow (tallyho/workflow.py:23-50)
  class Workflow:
- sym:6994 Ledger.balances (tallyho/ledger.py:46-50)
- sym:7004 Order (tallyho/models.py:64-109)
  class Order:
- sym:7001 OrderLine (tallyho/models.py:51-60)
- sym:6992 Ledger.post (tallyho/ledger.py:28-35)
- sym:6996 OrderStatus (tallyho/models.py:14-19)

---
tokens: 664/800
omitted 6 lower-ranked items (expand an id for detail):
- sym:7043 Quote (tallyho/pricing/quote.py:16-27)
- sym:7109 Workflow.__init__ (tallyho/workflow.py:24-27)
- sym:6986 EventBus (tallyho/events.py:11-22)
- sym:7030 CouponBook (tallyho/pricing/coupons.py:40-63)
- sym:7128 test_quote_taxes_only_taxable (tests/test_pricing.py:20-24)
- sym:7116 book (tests/conftest.py:12-13)
