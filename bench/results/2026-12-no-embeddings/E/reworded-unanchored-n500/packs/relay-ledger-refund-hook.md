## Task
# relay-ledger-refund · relay-ledger-refund · open
Goal: Money handed back to buyers must show in the books. Add a `Ledger` method with the arguments (on, purchase id, quote) that enters the repayment of a paid purchase whose takings went in through the ledger's existing method for takings.
Workspace: /home/op/bench-work/nb-e/ws/bfp6b19-relay-ledger-refund-av-1/relay-ledger-refund
Changed (0): nothing yet

## Map
- tallyho/ledger.py
- tallyho/workflow.py
- tallyho/events.py
- tallyho/pricing/coupons.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)

## Decisions & dead ends
Claims by earlier agents: check against the code; correct wrong ones with `av record --supersedes rec:…`
- rec:f9ccb476 attempt, open: Wrapping `CouponBook.add` in a bare try/except with a retry loop hid the real error and made the suite hang on the second pass.
  anchors: tallyho/pricing/coupons.py:CouponBook.add
- rec:93225acf decision, open: Event payloads carry money as integer minor units plus the currency co…
- rec:f2675c7c attempt, open: Adding type: ignore comments around `Ledger` to quiet the checker hid…

## Code
- sym:11971 Ledger (tallyho/ledger.py:24-53)
  class Ledger:
- sym:12092 Workflow.pay (tallyho/workflow.py:41-44)
  def pay(self, order: Order, on: date) -> None:
- sym:11973 Ledger.record_sale (tallyho/ledger.py:37-44)
- sym:12088 Workflow (tallyho/workflow.py:23-50)
  class Workflow:
- sym:11970 Entry (tallyho/ledger.py:15-20)
- sym:11974 Ledger.balances (tallyho/ledger.py:46-50)
- sym:11984 Order (tallyho/models.py:64-109)
- sym:12023 Quote (tallyho/pricing/quote.py:16-27)
- sym:11981 OrderLine (tallyho/models.py:51-60)
- sym:12089 Workflow.__init__ (tallyho/workflow.py:24-27)

---
tokens: 704/800
omitted 55 lower-ranked items (expand an id for detail):
- rec:509411df decision, open: Type hints on `Ledger` use the built-in generics (list[str], dict[str,…
- rec:ef4e74d9 note, open: `Ledger` is on the hot path of the nightly batch job; profile before a…
- rec:261656a4 note, open: `Ledger` reads files as UTF-8 explicitly; the platform default encodin…
- rec:d5d7fe42 attempt, open: Replacing the loop in `CouponBook` with a comprehension made it shorte…
- rec:7197d638 attempt, open: Tried calling `Ledger.record_sale` twice to force a refresh; the secon…
- … and 50 more
