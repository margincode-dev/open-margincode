## Task
# relay-quote-split · relay-quote-split · open
Goal: Shoppers want to share a bill evenly between several payers. Give `Quote` a method that takes the number of payers and says what every payer owes, as a list of amounts in the bill's currency; refuse a payer count below 1 with the package's usual exception.
Workspace: /home/op/bench-work/nb-e/ws/bfp6277-relay-quote-split-av-1/relay-quote-split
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
- rec:995d4bfe decision, open: Event payloads carry money as integer minor units plus the currency code: {"id": ..., "amount_minor": 4681, "currency": "USD"}. Never decimals or strings; consumers are in other languages.
  anchors: tallyho/workflow.py:Workflow
- rec:7b91acfe attempt, open: Currencies have different minor units (JPY 0 decimals, KWD 3). A fixed…
- rec:080e3e5d decision, open: `Quote` keeps its docstring as the one place its behaviour is describe…

## Code
- sym:9533 Quote (tallyho/pricing/quote.py:16-27)
  class Quote:
- sym:9535 quote_order (tallyho/pricing/quote.py:30-53)
- sym:9483 Ledger.record_sale (tallyho/ledger.py:37-44)
- sym:9534 Quote.lines (tallyho/pricing/quote.py:23-27)
- sym:9503 Money (tallyho/money.py:22-83)
- sym:9494 Order (tallyho/models.py:64-109)
- sym:9469 TallyError (tallyho/errors.py:4-5)
- sym:9511 Money.allocate (tallyho/money.py:63-68)
- sym:9528 PercentDiscount.__post_init__ (tallyho/pricing/discounts.py:30-32)

---
tokens: 724/800
omitted 131 lower-ranked items (expand an id for detail):
- tallyho/workflow.py
- tests/conftest.py
- tests/test_pricing.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- rec:6e97d4fc attempt, open: Wrapping `Quote` in a bare try/except with a retry loop hid the real e…
- rec:dc556bae note, open: The repr of objects around `Quote` shows up in logs, so keep it short…
- rec:72be4be2 attempt, open: Taxing each line separately (taxes.tax per line) and rounding per line…
- rec:04eee64e attempt, open: Wrapping `Order.currency` in a bare try/except with a retry loop hid t…
- … and 123 more
