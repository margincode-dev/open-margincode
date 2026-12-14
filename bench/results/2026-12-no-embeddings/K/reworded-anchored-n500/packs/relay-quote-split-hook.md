## Task
# relay-quote-split · relay-quote-split · open
Goal: Shoppers want to share a bill evenly between several payers. Give `Quote` a method that takes the number of payers and says what every payer owes, as a list of amounts in the bill's currency; refuse a payer count below 1 with the package's usual exception.
Workspace: /home/op/bench-work/nb-k/ws/bfp4058-relay-quote-split-av-1/relay-quote-split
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
- rec:96337be1 decision, open: Type hints on `Order.currency` use the built-in generics (list[str], dict[str, int]), not the typing aliases.
  anchors: tallyho/models.py:Order.currency
- rec:34fd9ad1 attempt, open: Wrapping `Quote` in a bare try/except with a retry loop hid the real error and made the suite hang on the second pass.
  anchors: tallyho/pricing/quote.py:Quote
- rec:36287901 attempt, open: Replacing the loop in `default_tax_table` with a comprehension made it…

## Code
- sym:9533 Quote (tallyho/pricing/quote.py:16-27)
  class Quote:
- sym:9535 quote_order (tallyho/pricing/quote.py:30-53)
- sym:9483 Ledger.record_sale (tallyho/ledger.py:37-44)
- sym:9469 TallyError (tallyho/errors.py:4-5)
- sym:9528 PercentDiscount.__post_init__ (tallyho/pricing/discounts.py:30-32)
- sym:9527 PercentDiscount (tallyho/pricing/discounts.py:27-35)
- sym:9583 iter_records (tallyho/store/scan.py:10-20)
- sym:9482 Ledger.post (tallyho/ledger.py:28-35)
- sym:9494 Order (tallyho/models.py:64-109)

---
tokens: 719/800
omitted 113 lower-ranked items (expand an id for detail):
- tallyho/workflow.py
- tests/conftest.py
- tests/test_pricing.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- rec:66f1785d decision, open: `Quote` keeps its docstring as the one place its behaviour is describe…
- rec:ac77c321 note, open: The repr of objects around `Quote` shows up in logs, so keep it short…
- rec:62e35c88 attempt, open: Tried calling `Ledger.record_sale` twice to force a refresh; the secon…
- rec:85a86539 attempt, open: Replacing the loop in the `quote` module with a comprehension made it…
- … and 105 more
