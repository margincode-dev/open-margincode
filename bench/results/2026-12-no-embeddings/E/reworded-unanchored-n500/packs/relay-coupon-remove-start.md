## Task
# relay-coupon-remove · relay-coupon-remove · open
Goal: Shops need to withdraw discount vouchers. Give the voucher register a `remove(...)` method: afterwards looking that voucher up finds nothing, and withdrawing one it never held is a no-op.
Workspace: /home/op/bench-work/nb-e/ws/bfp6b19-relay-coupon-remove-av-1/relay-coupon-remove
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
- rec:7154b6ff attempt, open: Tried calling `Coupon.discount` twice to force a refresh; the second call returned the same stale object and nothing updated.
  anchors: tallyho/pricing/coupons.py:Coupon.discount
- rec:3ce674b7 decision, open: Log lines from `Order.remove` go through the logging module, never print(), so operators can filter them by logger name.
  anchors: tallyho/models.py:Order.remove
- rec:ca3cf09b note, open: `Order.remove` is on the hot path of the nightly batch job; profile be…

## Code
- sym:11655 Order.remove (tallyho/models.py:86-89)
- sym:11739 MemoryStore.delete (tallyho/store/memory.py:34-37)
- sym:11676 Coupon.discount (tallyho/pricing/coupons.py:23-28)
- sym:11675 Coupon (tallyho/pricing/coupons.py:15-37)
  class Coupon:
- sym:11678 CouponBook (tallyho/pricing/coupons.py:40-63)
- sym:11690 apply_discounts (tallyho/pricing/discounts.py:46-67)
- sym:11652 Order (tallyho/models.py:64-109)
  class Order:
- sym:11680 CouponBook.add (tallyho/pricing/coupons.py:46-47)
- sym:11722 RecordStore.delete (tallyho/store/base.py:32-33)

---
tokens: 721/800
omitted 194 lower-ranked items (expand an id for detail):
- tallyho/report/table.py
- tallyho/store/base.py
- tallyho/store/jsonfile.py
- tallyho/validate.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- rec:ae5298d0 attempt, open: Wrapping `Repository.product` in a bare try/except with a retry loop h…
- rec:49e80488 attempt, open: Replacing the loop in the `models` module with a comprehension made it…
- rec:c4e79ac1 attempt, open: Adding type: ignore comments around `OrderStatus` to quiet the checker…
- rec:e8152e12 attempt, open: Caching what the `models` module returns in a module-level dict broke…
- … and 185 more
