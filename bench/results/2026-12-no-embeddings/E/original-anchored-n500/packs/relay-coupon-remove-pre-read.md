# tallyho/pricing/coupons.py

**av: recorded about `tallyho/pricing/coupons.py`** (by other tasks)
- rec:c875bf16 attempt, open: Tried calling `CouponBook.get` twice to force a refresh; the second call returned the same stale object and nothing updated.
  anchors: tallyho/pricing/coupons.py:CouponBook.get
- rec:40f0a9d4 attempt, open: Tried calling `Coupon.discount` twice to force a refresh; the second call returned the same stale object and nothing updated.
  anchors: tallyho/pricing/coupons.py:Coupon.discount
- rec:433cc06d attempt, open: Replacing the loop in `CouponBook` with a comprehension made it shorter but much harder to step through in a debugger, so it was reverted.
  anchors: tallyho/pricing/coupons.py:CouponBook
- rec:53351508 decision, open: `CouponBook` keeps its docstring as the one place its behaviour is described; the README only links to it.
  anchors: tallyho/pricing/coupons.py:CouponBook
- rec:1c3a52c2 note, open: Remember `CouponBook.discounts_for` is not thread-safe; each worker needs its own instance or an external lock.
  anchors: tallyho/pricing/coupons.py:CouponBook.discounts_for
- rec:468c0656 decision, open: `CouponBook.add` keeps its docstring as the one place its behaviour is described; the README only links to it.
  anchors: tallyho/pricing/coupons.py:CouponBook.add
Full text: `av expand <id>`.
Check them against the code; correct wrong ones with `av record --supersedes <id>`.
