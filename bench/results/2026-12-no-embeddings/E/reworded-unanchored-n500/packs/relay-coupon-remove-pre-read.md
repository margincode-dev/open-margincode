# tallyho/pricing/coupons.py

**av: recorded about `tallyho/pricing/coupons.py`** (by other tasks)
- rec:36c7c91e attempt, open: Tried calling `CouponBook.get` twice to force a refresh; the second call returned the same stale object and nothing updated.
  anchors: tallyho/pricing/coupons.py:CouponBook.get
- rec:e00d2eb8 attempt, open: Moving the imports inside `Coupon.discount` to speed up start-up saved under a millisecond and confused the linter.
  anchors: tallyho/pricing/coupons.py:Coupon.discount
- rec:f336710d note, open: Remember `CouponBook.discounts_for` is not thread-safe; each worker needs its own instance or an external lock.
  anchors: tallyho/pricing/coupons.py:CouponBook.discounts_for
- rec:9acaefb0 decision, open: `Coupon.discount` keeps its docstring as the one place its behaviour is described; the README only links to it.
  anchors: tallyho/pricing/coupons.py:Coupon.discount
- rec:95504b9c attempt, open: Replacing the loop in `CouponBook` with a comprehension made it shorter but much harder to step through in a debugger, so it was reverted.
  anchors: tallyho/pricing/coupons.py:CouponBook
- rec:868ee383 attempt, open: Caching what `Coupon` returns in a module-level dict broke tests that expect a fresh value per case.
  anchors: tallyho/pricing/coupons.py:Coupon
Full text: `av expand <id>`.
Check them against the code; correct wrong ones with `av record --supersedes <id>`.
