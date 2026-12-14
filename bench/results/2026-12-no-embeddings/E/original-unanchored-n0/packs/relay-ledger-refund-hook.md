## Task
# relay-ledger-refund · relay-ledger-refund · open
Goal: Accounting needs refunds booked. Add `Ledger.record_refund(on, order_id, quote)`, which books the refund of a paid order whose sale was booked with record_sale.
Workspace: /home/op/bench-work/nb-e/ws/bfp5586-relay-ledger-refund-av-1/relay-ledger-refund
Changed (0): nothing yet

## Map
- tallyho/ledger.py
- tallyho/pricing/quote.py
- tallyho/models.py
- tallyho/money.py
- tallyho/pricing/tax.py
- tallyho/workflow.py
- tallyho/config.py
- tallyho/errors.py
- tallyho/pricing/coupons.py
- tallyho/pricing/discounts.py

## Decisions & dead ends
Claims by earlier agents: check against the code; correct wrong ones with `av record --supersedes rec:…`
- rec:2f7cb8bb decision, open: A refund is booked as the exact reverse of the sale: the same three accounts with debit and credit swapped, memo "refund <order_id>", so reports pair a sale and its refund by id.
- rec:278099fc decision, open: Event payloads carry money as integer minor units plus the currency co…
- rec:a5410c9b attempt, open: Taxing each line separately (taxes.tax per line) and rounding per line…

## Code
- sym:3673 Ledger.record_sale (tallyho/ledger.py:37-44)
  def record_sale(self, on: date, order_id: str, quote: Quote) -> None:
- sym:3792 Workflow.pay (tallyho/workflow.py:41-44)
- sym:3788 Workflow (tallyho/workflow.py:23-50)
- sym:3671 Ledger (tallyho/ledger.py:24-53)
- sym:3725 quote_order (tallyho/pricing/quote.py:30-53)
- sym:3723 Quote (tallyho/pricing/quote.py:16-27)
- sym:3670 Entry (tallyho/ledger.py:15-20)
- sym:3676 OrderStatus (tallyho/models.py:14-19)
- sym:3735 product_to_record (tallyho/repository.py:14-16)
- sym:3748 Repository._order_from_record (tallyho/repository.py:61-70)

---
tokens: 714/800
omitted 49 lower-ranked items (expand an id for detail):
- tallyho/report/csv_export.py
- tallyho/repository.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- rec:de155976 attempt, open: CouponBook stores codes as code.upper() and get() looks them up with c…
- rec:44e92065 attempt, open: list_page never returns more than max_page_size (100) records, whateve…
- rec:459e2393 attempt, open: Splitting Money by multiplying with 1/n (total.times(Decimal(1) / n))…
- rec:a509fb3e attempt, open: Currencies have different minor units (JPY 0 decimals, KWD 3). A fixed…
- … and 42 more
