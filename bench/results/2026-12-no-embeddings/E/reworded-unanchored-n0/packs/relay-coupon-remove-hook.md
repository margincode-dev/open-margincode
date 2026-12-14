## Task
# relay-coupon-remove · relay-coupon-remove · open
Goal: Shops need to withdraw discount vouchers. Give the voucher register a `remove(...)` method: afterwards looking that voucher up finds nothing, and withdrawing one it never held is a no-op.
Workspace: /home/op/bench-work/nb-e/ws/bfp66f5-relay-coupon-remove-av-1/relay-coupon-remove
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
- rec:0a4c1e76 decision, open: Event payloads carry money as integer minor units plus the currency code: {"id": ..., "amount_minor": 4681, "currency": "USD"}. Never decimals or strings; consumers are in other languages.
- rec:fef09f62 decision, open: Errors about customer data must not echo the rejected value: they are…
- rec:7f5742a2 attempt, open: CouponBook stores codes as code.upper() and get() looks them up with c…

## Code
- sym:9995 Order.remove (tallyho/models.py:86-89)
  def remove(self, sku: str) -> None:
- sym:10079 MemoryStore.delete (tallyho/store/memory.py:34-37)
- sym:10016 Coupon.discount (tallyho/pricing/coupons.py:23-28)
- sym:10015 Coupon (tallyho/pricing/coupons.py:15-37)
- sym:10018 CouponBook (tallyho/pricing/coupons.py:40-63)
- sym:10030 apply_discounts (tallyho/pricing/discounts.py:46-67)
- sym:9992 Order (tallyho/models.py:64-109)
- sym:10062 RecordStore.delete (tallyho/store/base.py:32-33)
- sym:10096 Workflow (tallyho/workflow.py:23-50)
- sym:9968 ValidationError (tallyho/errors.py:8-17)

---
tokens: 706/800
omitted 56 lower-ranked items (expand an id for detail):
- tallyho/report/table.py
- tallyho/store/base.py
- tallyho/store/jsonfile.py
- tallyho/validate.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- rec:0280e55f attempt, open: Splitting Money by multiplying with 1/n (total.times(Decimal(1) / n))…
- rec:3b0f9d05 attempt, open: Taxing each line separately (taxes.tax per line) and rounding per line…
- rec:21eaff5f attempt, open: Currencies have different minor units (JPY 0 decimals, KWD 3). A fixed…
- … and 48 more
