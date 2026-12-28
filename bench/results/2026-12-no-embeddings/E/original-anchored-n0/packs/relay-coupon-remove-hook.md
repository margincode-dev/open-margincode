## Task
# relay-coupon-remove · relay-coupon-remove · open
Goal: Shops need to withdraw coupons. Add `CouponBook.remove(code)`: afterwards `get` no longer finds that coupon, and removing a code the book does not know does nothing.
Workspace: /home/op/bench-work/nb-e/ws/bfp4ccd-relay-coupon-remove-av-1/relay-coupon-remove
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
- rec:053a588a attempt, open: CouponBook stores codes as code.upper() and get() looks them up with code.strip().upper(). Indexing _by_code with the code as typed misses ' save10 ' or 'save10'.
  anchors: tallyho/pricing/coupons.py:CouponBook
- rec:6585aa2b decision, open: Event payloads carry money as integer minor units plus the currency co…
- rec:0bb77fe0 attempt, open: Splitting Money by multiplying with 1/n (total.times(Decimal(1) / n))…
- rec:1a5fc20f attempt, open: list_page never returns more than max_page_size (100) records, whateve…

## Code
- sym:58 CouponBook (tallyho/pricing/coupons.py:40-63)
  class CouponBook:
- sym:61 CouponBook.get (tallyho/pricing/coupons.py:49-50)
- sym:60 CouponBook.add (tallyho/pricing/coupons.py:46-47)
- sym:59 CouponBook.__init__ (tallyho/pricing/coupons.py:43-44)
- sym:62 CouponBook.discounts_for (tallyho/pricing/coupons.py:52-63)
- sym:55 Coupon (tallyho/pricing/coupons.py:15-37)
  class Coupon:
- sym:137 Workflow.__init__ (tallyho/workflow.py:24-27)
- sym:32 Order (tallyho/models.py:64-109)
- sym:73 quote_order (tallyho/pricing/quote.py:30-53)

---
tokens: 694/800
omitted 12 lower-ranked items (expand an id for detail):
- rec:fd168464 attempt, open: Currencies have different minor units (JPY 0 decimals, KWD 3). A fixed…
- rec:121e3760 attempt, open: Taxing each line separately (taxes.tax per line) and rounding per line…
- rec:0cb61004 decision, open: A refund is booked as the exact reverse of the sale: the same three ac…
- rec:d713fc39 decision, open: Order ids are "o" plus a six-digit zero-padded sequence (o000001, o000…
- rec:81b0c633 decision, open: Errors about customer data must not echo the rejected value: they are…
- … and 7 more
