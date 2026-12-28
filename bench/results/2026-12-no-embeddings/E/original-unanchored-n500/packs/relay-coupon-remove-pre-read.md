# tallyho/pricing/coupons.py

**av: recorded about `tallyho/pricing/coupons.py`** (by other tasks)
- rec:352ea22a attempt, open: Tried calling `Coupon.discount` twice to force a refresh; the second call returned the same stale object and nothing updated.
  anchors: tallyho/pricing/coupons.py:Coupon.discount
- rec:1cbfab7f attempt, open: Replacing the loop in `CouponBook` with a comprehension made it shorter but much harder to step through in a debugger, so it was reverted.
  anchors: tallyho/pricing/coupons.py:CouponBook
- rec:dc97d92f decision, open: `CouponBook` keeps its docstring as the one place its behaviour is described; the README only links to it.
  anchors: tallyho/pricing/coupons.py:CouponBook
- rec:df8a440f note, open: Remember `CouponBook.discounts_for` is not thread-safe; each worker needs its own instance or an external lock.
  anchors: tallyho/pricing/coupons.py:CouponBook.discounts_for
- rec:558d1062 decision, open: `CouponBook.add` keeps its docstring as the one place its behaviour is described; the README only links to it.
  anchors: tallyho/pricing/coupons.py:CouponBook.add
- rec:b5a3c097 decision, open: New optional parameters of `CouponBook.add` are keyword-only (after *), so call sites stay readable when options are added.
  anchors: tallyho/pricing/coupons.py:CouponBook.add
Full text: `av expand <id>`.
Check them against the code; correct wrong ones with `av record --supersedes <id>`.
