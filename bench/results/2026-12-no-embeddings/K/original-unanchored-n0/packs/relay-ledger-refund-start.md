## Task
# relay-ledger-refund · relay-ledger-refund · open
Goal: Accounting needs refunds booked. Add `Ledger.record_refund(on, order_id, quote)`, which books the refund of a paid order whose sale was booked with record_sale.
Workspace: /home/op/bench-work/nb-k/ws/bfp3409-relay-ledger-refund-av-1/relay-ledger-refund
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
- tallyho/repository.py

## Code
- sym:3673 Ledger.record_sale (tallyho/ledger.py:37-44)
  def record_sale(self, on: date, order_id: str, quote: Quote) -> None:
- sym:3792 Workflow.pay (tallyho/workflow.py:41-44)
  def pay(self, order: Order, on: date) -> None:
- sym:3725 quote_order (tallyho/pricing/quote.py:30-53)
- sym:3723 Quote (tallyho/pricing/quote.py:16-27)
  class Quote:
- sym:3676 OrderStatus (tallyho/models.py:14-19)
- sym:3788 Workflow (tallyho/workflow.py:23-50)
  class Workflow:
- sym:3671 Ledger (tallyho/ledger.py:24-53)
- sym:3787 _ALLOWED (tallyho/workflow.py:14-20)
- sym:3672 Ledger.post (tallyho/ledger.py:28-35)
- sym:3685 Order.currency (tallyho/models.py:73-74)
- sym:3693 Money (tallyho/money.py:22-83)
- sym:3695 Money.zero (tallyho/money.py:36-37)
- sym:3706 total (tallyho/money.py:86-91)
- sym:3728 TaxTable.tax (tallyho/pricing/tax.py:25-26)
- sym:3658 load_config (tallyho/config.py:23-47)

---
tokens: 707/800
omitted 33 lower-ranked items (expand an id for detail):
- tallyho/report/csv_export.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- sym:3660 ValidationError (tallyho/errors.py:8-17)
- sym:3670 Entry (tallyho/ledger.py:15-20)
- sym:3674 Ledger.balances (tallyho/ledger.py:46-50)
- sym:3683 OrderLine.subtotal (tallyho/models.py:59-60)
- sym:3684 Order (tallyho/models.py:64-109)
- sym:3688 Order.subtotal (tallyho/models.py:92-93)
- sym:3692 _exponent (tallyho/money.py:14-18)
- … and 24 more
