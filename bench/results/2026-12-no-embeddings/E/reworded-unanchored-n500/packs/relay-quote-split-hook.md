## Task
# relay-quote-split · relay-quote-split · open
Goal: Shoppers want to share a bill evenly between several payers. Give `Quote` a method that takes the number of payers and says what every payer owes, as a list of amounts in the bill's currency; refuse a payer count below 1 with the package's usual exception.
Workspace: /home/op/bench-work/nb-e/ws/bfp6b19-relay-quote-split-av-1/relay-quote-split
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
- rec:bd26782f decision, open: Event payloads carry money as integer minor units plus the currency code: {"id": ..., "amount_minor": 4681, "currency": "USD"}. Never decimals or strings; consumers are in other languages.
- rec:3a499a9f attempt, open: Currencies have different minor units (JPY 0 decimals, KWD 3). A fixed…
- rec:36574c92 decision, open: `Quote` keeps its docstring as the one place its behaviour is describe…

## Code
- sym:12853 Quote (tallyho/pricing/quote.py:16-27)
  class Quote:
- sym:12855 quote_order (tallyho/pricing/quote.py:30-53)
- sym:12803 Ledger.record_sale (tallyho/ledger.py:37-44)
- sym:12854 Quote.lines (tallyho/pricing/quote.py:23-27)
  def lines(self) -> list[str]:
- sym:12823 Money (tallyho/money.py:22-83)
- sym:12814 Order (tallyho/models.py:64-109)
- sym:12789 TallyError (tallyho/errors.py:4-5)
- sym:12831 Money.allocate (tallyho/money.py:63-68)
- sym:12848 PercentDiscount.__post_init__ (tallyho/pricing/discounts.py:30-32)

---
tokens: 722/800
omitted 129 lower-ranked items (expand an id for detail):
- tallyho/workflow.py
- tests/conftest.py
- tests/test_pricing.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- rec:a317142d attempt, open: Wrapping `Quote` in a bare try/except with a retry loop hid the real e…
- rec:9f290b3e note, open: The repr of objects around `Quote` shows up in logs, so keep it short…
- rec:c05d42de attempt, open: Wrapping `Order.currency` in a bare try/except with a retry loop hid t…
- rec:7d570010 attempt, open: Wrapping `total` in a bare try/except with a retry loop hid the real e…
- … and 121 more
