## Task
# relay-quote-split · relay-quote-split · open
Goal: Shoppers want to share a bill evenly between several payers. Give `Quote` a method that takes the number of payers and says what every payer owes, as a list of amounts in the bill's currency; refuse a payer count below 1 with the package's usual exception.
Workspace: /home/op/bench-work/nb-e/ws/bfp66f5-relay-quote-split-av-1/relay-quote-split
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
- rec:795ce346 attempt, open: Currencies have different minor units (JPY 0 decimals, KWD 3). A fixed :.2f or minor/100 prints 1200 yen as 12.00 and drops a KWD digit. Take the decimals from _exponent(currency).
- rec:ccfc5b68 attempt, open: Taxing each line separately (taxes.tax per line) and rounding per line…
- rec:46123180 decision, open: Event payloads carry money as integer minor units plus the currency co…

## Code
- sym:11193 Quote (tallyho/pricing/quote.py:16-27)
  class Quote:
- sym:11195 quote_order (tallyho/pricing/quote.py:30-53)
- sym:11143 Ledger.record_sale (tallyho/ledger.py:37-44)
- sym:11194 Quote.lines (tallyho/pricing/quote.py:23-27)
  def lines(self) -> list[str]:
- sym:11163 Money (tallyho/money.py:22-83)
- sym:11154 Order (tallyho/models.py:64-109)
- sym:11129 TallyError (tallyho/errors.py:4-5)
- sym:11171 Money.allocate (tallyho/money.py:63-68)
- sym:11188 PercentDiscount.__post_init__ (tallyho/pricing/discounts.py:30-32)

---
tokens: 719/800
omitted 36 lower-ranked items (expand an id for detail):
- tallyho/workflow.py
- tests/conftest.py
- tests/test_pricing.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- rec:b787b5ee attempt, open: Splitting Money by multiplying with 1/n (total.times(Decimal(1) / n))…
- rec:25192f1f attempt, open: list_page never returns more than max_page_size (100) records, whateve…
- rec:b07b40fb attempt, open: CouponBook stores codes as code.upper() and get() looks them up with c…
- rec:07010bb2 decision, open: A refund is booked as the exact reverse of the sale: the same three ac…
- … and 28 more
