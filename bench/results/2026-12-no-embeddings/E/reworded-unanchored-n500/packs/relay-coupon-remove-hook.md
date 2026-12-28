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
- rec:9ed2453d attempt, open: Tried calling `apply_discounts` twice to force a refresh; the second call returned the same stale object and nothing updated.
  anchors: tallyho/pricing/discounts.py:apply_discounts
- rec:3ce674b7 decision, open: Log lines from `Order.remove` go through the logging module, never pri…

## Code
- sym:11655 Order.remove (tallyho/models.py:86-89)
  def remove(self, sku: str) -> None:
- sym:11739 MemoryStore.delete (tallyho/store/memory.py:34-37)
- sym:11676 Coupon.discount (tallyho/pricing/coupons.py:23-28)
- sym:11675 Coupon (tallyho/pricing/coupons.py:15-37)
- sym:11678 CouponBook (tallyho/pricing/coupons.py:40-63)
- sym:11690 apply_discounts (tallyho/pricing/discounts.py:46-67)
- sym:11652 Order (tallyho/models.py:64-109)
- sym:11722 RecordStore.delete (tallyho/store/base.py:32-33)
- sym:11756 Workflow (tallyho/workflow.py:23-50)

---
tokens: 726/800
omitted 221 lower-ranked items (expand an id for detail):
- tallyho/report/table.py
- tallyho/store/base.py
- tallyho/store/jsonfile.py
- tallyho/validate.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- rec:ca3cf09b note, open: `Order.remove` is on the hot path of the nightly batch job; profile be…
- rec:36c7c91e attempt, open: Tried calling `CouponBook.get` twice to force a refresh; the second ca…
- rec:e00d2eb8 attempt, open: Moving the imports inside `Coupon.discount` to speed up start-up saved…
- rec:c3471bea attempt, open: Moving the imports inside the `coupons` module to speed up start-up sa…
- … and 212 more
