# tallyho/pricing/coupons.py

**av: recorded about `tallyho/pricing/coupons.py`** (by other tasks)
- rec:14320540 attempt, open: Tried calling `CouponBook.get` twice to force a refresh; the second call returned the same stale object and nothing updated.
  anchors: tallyho/pricing/coupons.py:CouponBook.get
- rec:c6f61437 attempt, open: Tried calling `Coupon.discount` twice to force a refresh; the second call returned the same stale object and nothing updated.
  anchors: tallyho/pricing/coupons.py:Coupon.discount
- rec:b107f582 note, open: Remember `CouponBook.discounts_for` is not thread-safe; each worker needs its own instance or an external lock.
  anchors: tallyho/pricing/coupons.py:CouponBook.discounts_for
- rec:2169564f note, open: `CouponBook.get` reads files as UTF-8 explicitly; the platform default encoding differs on the Windows build agents.
  anchors: tallyho/pricing/coupons.py:CouponBook.get
- rec:ea95ba01 decision, open: `CouponBook` keeps its docstring as the one place its behaviour is described; the README only links to it.
  anchors: tallyho/pricing/coupons.py:CouponBook
- rec:362f512e decision, open: Tests for `CouponBook` build their inputs with small factory helpers in conftest, not shared module-level objects.
  anchors: tallyho/pricing/coupons.py:CouponBook
Full text: `av expand <id>`.
Check them against the code; correct wrong ones with `av record --supersedes <id>`.
