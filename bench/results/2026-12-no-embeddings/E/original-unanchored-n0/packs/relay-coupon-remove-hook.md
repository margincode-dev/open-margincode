## Task
# relay-coupon-remove · relay-coupon-remove · open
Goal: Shops need to withdraw coupons. Add `CouponBook.remove(code)`: afterwards `get` no longer finds that coupon, and removing a code the book does not know does nothing.
Workspace: /home/op/bench-work/nb-e/ws/bfp5586-relay-coupon-remove-av-1/relay-coupon-remove
Changed (0): nothing yet

## Map
- repo map (35 files):
  .gitignore
  README.md
  pyproject.toml
  tallyho/ (25 files)
  tests/ (7 files)

## Decisions & dead ends
Claims by earlier agents: check against the code; correct wrong ones with `av record --supersedes rec:…`
- rec:f4955066 attempt, open: CouponBook stores codes as code.upper() and get() looks them up with code.strip().upper(). Indexing _by_code with the code as typed misses ' save10 ' or 'save10'.
- rec:e944f7a5 decision, open: Event payloads carry money as integer minor units plus the currency co…
- rec:4d722ed6 attempt, open: Splitting Money by multiplying with 1/n (total.times(Decimal(1) / n))…
- rec:b275156e attempt, open: list_page never returns more than max_page_size (100) records, whateve…

## Code
- sym:3378 CouponBook (tallyho/pricing/coupons.py:40-63)
  class CouponBook:
- sym:3381 CouponBook.get (tallyho/pricing/coupons.py:49-50)
  def get(self, code: str) -> Coupon | None:
- sym:3380 CouponBook.add (tallyho/pricing/coupons.py:46-47)
- sym:3379 CouponBook.__init__ (tallyho/pricing/coupons.py:43-44)
- sym:3382 CouponBook.discounts_for (tallyho/pricing/coupons.py:52-63)
- sym:3375 Coupon (tallyho/pricing/coupons.py:15-37)
- sym:3457 Workflow.__init__ (tallyho/workflow.py:24-27)
- sym:3352 Order (tallyho/models.py:64-109)
- sym:3393 quote_order (tallyho/pricing/quote.py:30-53)

---
tokens: 702/800
omitted 12 lower-ranked items (expand an id for detail):
- rec:01a5f47e attempt, open: Currencies have different minor units (JPY 0 decimals, KWD 3). A fixed…
- rec:9a2ea5d1 attempt, open: Taxing each line separately (taxes.tax per line) and rounding per line…
- rec:4ddcdcc4 decision, open: A refund is booked as the exact reverse of the sale: the same three ac…
- rec:9111c419 decision, open: Order ids are "o" plus a six-digit zero-padded sequence (o000001, o000…
- rec:03cdb2f3 decision, open: Errors about customer data must not echo the rejected value: they are…
- … and 7 more
