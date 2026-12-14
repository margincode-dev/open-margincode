## Task
# relay-coupon-remove · relay-coupon-remove · open
Goal: Shops need to withdraw discount vouchers. Give the voucher register a `remove(...)` method: afterwards looking that voucher up finds nothing, and withdrawing one it never held is a no-op.
Workspace: /home/op/bench-work/nb-k/ws/bfp4058-relay-coupon-remove-av-1/relay-coupon-remove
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
- rec:151906eb attempt, open: Tried calling `Coupon.discount` twice to force a refresh; the second call returned the same stale object and nothing updated.
  anchors: tallyho/pricing/coupons.py:Coupon.discount
- rec:f79567a6 decision, open: Log lines from `Order.remove` go through the logging module, never print(), so operators can filter them by logger name.
  anchors: tallyho/models.py:Order.remove
- rec:fe396b45 note, open: `Order.remove` is on the hot path of the nightly batch job; profile be…

## Code
- sym:8335 Order.remove (tallyho/models.py:86-89)
- sym:8419 MemoryStore.delete (tallyho/store/memory.py:34-37)
- sym:8356 Coupon.discount (tallyho/pricing/coupons.py:23-28)
- sym:8370 apply_discounts (tallyho/pricing/discounts.py:46-67)
- sym:8402 RecordStore.delete (tallyho/store/base.py:32-33)
- sym:8368 FixedDiscount (tallyho/pricing/discounts.py:39-43)
- sym:8363 Discount (tallyho/pricing/discounts.py:17-23)
- sym:8308 ValidationError (tallyho/errors.py:8-17)
- sym:8324 OrderStatus (tallyho/models.py:14-19)
- sym:8390 Repository.product (tallyho/repository.py:41-42)

---
tokens: 715/800
omitted 190 lower-ranked items (expand an id for detail):
- tallyho/report/table.py
- tallyho/store/base.py
- tallyho/store/jsonfile.py
- tallyho/validate.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- rec:118ca392 attempt, open: Wrapping `Repository.product` in a bare try/except with a retry loop h…
- rec:841be23b attempt, open: Replacing the loop in the `models` module with a comprehension made it…
- rec:73846ff2 attempt, open: Adding type: ignore comments around `OrderStatus` to quiet the checker…
- rec:add0d827 attempt, open: Caching what the `models` module returns in a module-level dict broke…
- … and 181 more
