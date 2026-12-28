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
- rec:5fc36fd9 decision, open: Errors about customer data must not echo the rejected value: they are logged and sent to support. Say what is wrong ("invalid region"), set field=, never include the value.
  anchors: tallyho/validate.py:check_region
- rec:7c7c7bee attempt, open: Taxing each line separately (taxes.tax per line) and rounding per line…

## Code
- sym:6675 Order.remove (tallyho/models.py:86-89)
- sym:6759 MemoryStore.delete (tallyho/store/memory.py:34-37)
- sym:6696 Coupon.discount (tallyho/pricing/coupons.py:23-28)
- sym:6710 apply_discounts (tallyho/pricing/discounts.py:46-67)
- sym:6742 RecordStore.delete (tallyho/store/base.py:32-33)
- sym:6708 FixedDiscount (tallyho/pricing/discounts.py:39-43)
  class FixedDiscount(Discount):
- sym:6703 Discount (tallyho/pricing/discounts.py:17-23)
  class Discount:
- sym:6648 ValidationError (tallyho/errors.py:8-17)
- sym:6664 OrderStatus (tallyho/models.py:14-19)
- sym:6712 Quote.lines (tallyho/pricing/quote.py:23-27)
- sym:6730 Repository.product (tallyho/repository.py:41-42)

---
tokens: 726/800
omitted 42 lower-ranked items (expand an id for detail):
- tallyho/report/table.py
- tallyho/store/base.py
- tallyho/store/jsonfile.py
- tallyho/validate.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- rec:35d76ee8 attempt, open: Splitting Money by multiplying with 1/n (total.times(Decimal(1) / n))…
- rec:1563fdb3 decision, open: Product slugs are the slugified SKU and name together: MUG-1 "Blue mug…
- sym:6647 TallyError (tallyho/errors.py:4-5)
- sym:6660 Ledger.post (tallyho/ledger.py:28-35)
- sym:6665 Product (tallyho/models.py:23-35)
- … and 32 more
