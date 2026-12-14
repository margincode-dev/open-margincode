# tallyho/pricing/coupons.py

**av: recorded about `tallyho/pricing/coupons.py`** (by other tasks)
- rec:6c41d022 attempt, open: CouponBook stores codes as code.upper() and get() looks them up with code.strip().upper(). Indexing _by_code with the code as typed misses ' save10 ' or 'save10'.
  anchors: tallyho/pricing/coupons.py:CouponBook
Full text: `av expand <id>`.
Check them against the code; correct wrong ones with `av record --supersedes <id>`.
