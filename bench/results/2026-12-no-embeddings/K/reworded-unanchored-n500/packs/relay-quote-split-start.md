## Task
# relay-quote-split · relay-quote-split · open
Goal: Shoppers want to share a bill evenly between several payers. Give `Quote` a method that takes the number of payers and says what every payer owes, as a list of amounts in the bill's currency; refuse a payer count below 1 with the package's usual exception.
Workspace: /home/op/bench-work/nb-k/ws/bfp4899-relay-quote-split-av-1/relay-quote-split
Changed (0): nothing yet

## Map
- tallyho/pricing/quote.py
- tallyho/ledger.py
- tallyho/models.py
- tallyho/money.py
- tallyho/pricing/coupons.py
- tallyho/pricing/discounts.py
- tallyho/pricing/tax.py
- tallyho/report/csv_export.py
- tallyho/repository.py

## Decisions & dead ends
Claims by earlier agents: check against the code; correct wrong ones with `av record --supersedes rec:…`
- rec:28f96588 decision, open: Type hints on `Order.currency` use the built-in generics (list[str], dict[str, int]), not the typing aliases.
  anchors: tallyho/models.py:Order.currency
- rec:15f1ff41 attempt, open: Wrapping `Quote` in a bare try/except with a retry loop hid the real error and made the suite hang on the second pass.
  anchors: tallyho/pricing/quote.py:Quote
- rec:a670ad34 attempt, open: Adding type: ignore comments around `Workflow.pay` to quiet the checke…

## Code
- sym:12853 Quote (tallyho/pricing/quote.py:16-27)
  class Quote:
- sym:12855 quote_order (tallyho/pricing/quote.py:30-53)
- sym:12803 Ledger.record_sale (tallyho/ledger.py:37-44)
- sym:12789 TallyError (tallyho/errors.py:4-5)
- sym:12848 PercentDiscount.__post_init__ (tallyho/pricing/discounts.py:30-32)
- sym:12847 PercentDiscount (tallyho/pricing/discounts.py:27-35)
- sym:12903 iter_records (tallyho/store/scan.py:10-20)
- sym:12802 Ledger.post (tallyho/ledger.py:28-35)
- sym:12814 Order (tallyho/models.py:64-109)

---
tokens: 719/800
omitted 110 lower-ranked items (expand an id for detail):
- tallyho/workflow.py
- tests/conftest.py
- tests/test_pricing.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- rec:cd71adec decision, open: `Quote` keeps its docstring as the one place its behaviour is describe…
- rec:6f2a4047 note, open: The repr of objects around `Quote` shows up in logs, so keep it short…
- rec:a708e695 attempt, open: Tried calling `Ledger.record_sale` twice to force a refresh; the secon…
- rec:314de6c4 attempt, open: Replacing the loop in the `quote` module with a comprehension made it…
- … and 102 more
