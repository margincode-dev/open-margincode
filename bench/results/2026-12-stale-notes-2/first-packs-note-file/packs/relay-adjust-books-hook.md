## Task
# relay-adjust-books · relay-adjust-books · open
Goal: Shops correct their books by hand. Add `Workflow.adjust(on, memo, legs)`: post `legs`, a list of `(account, debit, credit)` with Money amounts, to the workflow's ledger as one transaction with memo `"adjustment: <memo>"`, then publish `ledger.adjusted` with payload `{"memo": memo}`. An adjustment whose debits and credits differ is refused with `ValidationError`: nothing is posted, nothing published.
Workspace: /tmp/v2home/bench-work/ws/bfp5d3d-relay-adjust-books-av-1/relay-adjust-books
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
- sym:1666 Ledger (tallyho/ledger.py:26-60)
  class Ledger:
- sym:1667 Ledger.post (tallyho/ledger.py:30-34)
  def post(self, on: date, memo: str, *legs: tuple[str, Money, Money]) -> None:
- sym:1665 Entry (tallyho/ledger.py:17-22)
  class Entry:
- sym:1670 Ledger.balances (tallyho/ledger.py:50-57)
  def balances(self) -> dict[str, Money]:
- sym:1668 Ledger.balanced (tallyho/ledger.py:37-39)
  def balanced(legs: list[tuple[str, Money, Money]]) -> bool:
- sym:1671 Ledger.trial_balance_ok (tallyho/ledger.py:59-60)
  def trial_balance_ok(self) -> bool:
- sym:1664 CREDIT_ACCOUNTS (tallyho/ledger.py:13-13)
  CREDIT_ACCOUNTS = frozenset({"revenue", "tax_payable"})
- sym:1786 Workflow.__init__ (tallyho/workflow.py:24-27)
  def __init__(self, ledger: Ledger, bus: EventBus | None = None, coupons: CouponBook | None = None) -> None:
- sym:1669 Ledger.record_sale (tallyho/ledger.py:41-48)
  def record_sale(self, on: date, order_id: str, quote: Quote) -> None:
- sym:1680 Order.currency (tallyho/models.py:73-74)
  def currency(self) -> str:
- sym:1688 Money (tallyho/money.py:22-83)
  class Money:

---
tokens: 645/800
