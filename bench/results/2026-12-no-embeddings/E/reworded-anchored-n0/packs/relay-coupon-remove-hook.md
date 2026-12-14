## Task
# relay-coupon-remove · relay-coupon-remove · open
Goal: Shops need to withdraw discount vouchers. Give the voucher register a `remove(...)` method: afterwards looking that voucher up finds nothing, and withdrawing one it never held is a no-op.
Workspace: /home/op/bench-work/nb-e/ws/bfp5e2c-relay-coupon-remove-av-1/relay-coupon-remove
Changed (0): nothing yet

## Map
- tallyho/models.py
- tallyho/errors.py
- tallyho/pricing/quote.py
- tallyho/repository.py
- tallyho/store/memory.py
- tallyho/ledger.py
- tallyho/money.py
- tallyho/pricing/coupons.py
- tallyho/pricing/discounts.py
- tallyho/pricing/tax.py

## Decisions & dead ends
Claims by earlier agents: check against the code; correct wrong ones with `av record --supersedes rec:…`
- rec:957920a6 decision, open: Event payloads carry money as integer minor units plus the currency code: {"id": ..., "amount_minor": 4681, "currency": "USD"}. Never decimals or strings; consumers are in other languages.
  anchors: tallyho/workflow.py:Workflow
- rec:5fc36fd9 decision, open: Errors about customer data must not echo the rejected value: they are…
- rec:35d76ee8 attempt, open: Splitting Money by multiplying with 1/n (total.times(Decimal(1) / n))…

## Code
- sym:6675 Order.remove (tallyho/models.py:86-89)
  def remove(self, sku: str) -> None:
- sym:6759 MemoryStore.delete (tallyho/store/memory.py:34-37)
- sym:6696 Coupon.discount (tallyho/pricing/coupons.py:23-28)
- sym:6695 Coupon (tallyho/pricing/coupons.py:15-37)
  class Coupon:
- sym:6698 CouponBook (tallyho/pricing/coupons.py:40-63)
- sym:6710 apply_discounts (tallyho/pricing/discounts.py:46-67)
- sym:6672 Order (tallyho/models.py:64-109)
- sym:6742 RecordStore.delete (tallyho/store/base.py:32-33)
- sym:6776 Workflow (tallyho/workflow.py:23-50)

---
tokens: 727/800
omitted 57 lower-ranked items (expand an id for detail):
- tallyho/report/table.py
- tallyho/store/base.py
- tallyho/store/jsonfile.py
- tallyho/validate.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- rec:7c7c7bee attempt, open: Taxing each line separately (taxes.tax per line) and rounding per line…
- rec:fd44360e attempt, open: CouponBook stores codes as code.upper() and get() looks them up with c…
- rec:6be954ef attempt, open: Currencies have different minor units (JPY 0 decimals, KWD 3). A fixed…
- rec:c260e909 attempt, open: list_page never returns more than max_page_size (100) records, whateve…
- … and 48 more
