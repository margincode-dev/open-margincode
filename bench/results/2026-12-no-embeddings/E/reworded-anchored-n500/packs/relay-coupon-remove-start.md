## Task
# relay-coupon-remove · relay-coupon-remove · open
Goal: Shops need to withdraw discount vouchers. Give the voucher register a `remove(...)` method: afterwards looking that voucher up finds nothing, and withdrawing one it never held is a no-op.
Workspace: /home/op/bench-work/nb-e/ws/bfp6277-relay-coupon-remove-av-1/relay-coupon-remove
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
- rec:ed79271f attempt, open: Tried calling `Coupon.discount` twice to force a refresh; the second call returned the same stale object and nothing updated.
  anchors: tallyho/pricing/coupons.py:Coupon.discount
- rec:64a41954 decision, open: Log lines from `Order.remove` go through the logging module, never print(), so operators can filter them by logger name.
  anchors: tallyho/models.py:Order.remove
- rec:633bafad note, open: `Order.remove` is on the hot path of the nightly batch job; profile be…

## Code
- sym:8335 Order.remove (tallyho/models.py:86-89)
  def remove(self, sku: str) -> None:
- sym:8419 MemoryStore.delete (tallyho/store/memory.py:34-37)
- sym:8356 Coupon.discount (tallyho/pricing/coupons.py:23-28)
- sym:8355 Coupon (tallyho/pricing/coupons.py:15-37)
- sym:8358 CouponBook (tallyho/pricing/coupons.py:40-63)
- sym:8370 apply_discounts (tallyho/pricing/discounts.py:46-67)
- sym:8332 Order (tallyho/models.py:64-109)
- sym:8360 CouponBook.add (tallyho/pricing/coupons.py:46-47)
- sym:8402 RecordStore.delete (tallyho/store/base.py:32-33)

---
tokens: 726/800
omitted 198 lower-ranked items (expand an id for detail):
- tallyho/report/table.py
- tallyho/store/base.py
- tallyho/store/jsonfile.py
- tallyho/validate.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- rec:0f1b9bb4 attempt, open: Wrapping `Repository.product` in a bare try/except with a retry loop h…
- rec:25f2128e attempt, open: Replacing the loop in the `models` module with a comprehension made it…
- rec:0b7f6ff2 attempt, open: Adding type: ignore comments around `OrderStatus` to quiet the checker…
- rec:f87244f4 attempt, open: Caching what the `models` module returns in a module-level dict broke…
- … and 189 more
