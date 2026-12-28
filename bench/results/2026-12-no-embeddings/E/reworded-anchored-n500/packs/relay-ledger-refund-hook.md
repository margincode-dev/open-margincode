## Task
# relay-ledger-refund · relay-ledger-refund · open
Goal: Money handed back to buyers must show in the books. Add a `Ledger` method with the arguments (on, purchase id, quote) that enters the repayment of a paid purchase whose takings went in through the ledger's existing method for takings.
Workspace: /home/op/bench-work/nb-e/ws/bfp6277-relay-ledger-refund-av-1/relay-ledger-refund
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
- rec:1db35cff attempt, open: Wrapping `CouponBook.add` in a bare try/except with a retry loop hid the real error and made the suite hang on the second pass.
  anchors: tallyho/pricing/coupons.py:CouponBook.add
- rec:6f2efd04 decision, open: Event payloads carry money as integer minor units plus the currency co…
- rec:a509329e attempt, open: Tried calling `FixedDiscount` twice to force a refresh; the second cal…

## Code
- sym:8651 Ledger (tallyho/ledger.py:24-53)
  class Ledger:
- sym:8772 Workflow.pay (tallyho/workflow.py:41-44)
- sym:8653 Ledger.record_sale (tallyho/ledger.py:37-44)
- sym:8768 Workflow (tallyho/workflow.py:23-50)
  class Workflow:
- sym:8650 Entry (tallyho/ledger.py:15-20)
  class Entry:
- sym:8654 Ledger.balances (tallyho/ledger.py:46-50)
  def balances(self) -> dict[str, Money]:
- sym:8664 Order (tallyho/models.py:64-109)
  class Order:
- sym:8703 Quote (tallyho/pricing/quote.py:16-27)
  class Quote:
- sym:8661 OrderLine (tallyho/models.py:51-60)

---
tokens: 704/800
omitted 57 lower-ranked items (expand an id for detail):
- rec:5a46b053 attempt, open: Adding type: ignore comments around `Ledger` to quiet the checker hid…
- rec:849b6290 decision, open: Type hints on `Ledger` use the built-in generics (list[str], dict[str,…
- rec:36984a70 note, open: `Ledger` is on the hot path of the nightly batch job; profile before a…
- rec:799b1d22 note, open: `Ledger` reads files as UTF-8 explicitly; the platform default encodin…
- rec:45b97fe3 attempt, open: Replacing the loop in `CouponBook` with a comprehension made it shorte…
- … and 52 more
