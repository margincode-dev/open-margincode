## Task
# relay-order-ids · relay-order-ids · open
Goal: Add a `Repository` method that gives the identifier to hand out for the next purchase.
Workspace: /home/op/bench-work/nb-e/ws/bfp5e2c-relay-order-ids-av-1/relay-order-ids
Changed (0): nothing yet

## Map
- tallyho/repository.py
- tallyho/cli.py
- tallyho/config.py
- tallyho/report/csv_export.py
- tallyho/report/table.py
- tallyho/store/jsonfile.py
- tallyho/store/memory.py
- tallyho/text.py
- tests/test_store.py

## Decisions & dead ends
Claims by earlier agents: check against the code; correct wrong ones with `av record --supersedes rec:…`
- rec:6e76f6d0 attempt, open: Splitting Money by multiplying with 1/n (total.times(Decimal(1) / n)) drops or adds cents, so the parts stop adding up to the total. Money.allocate(n) splits exactly.
  anchors: tallyho/money.py:Money.allocate
- rec:1731eee0 decision, open: Order ids are "o" plus a six-digit zero-padded sequence (o000001, o000…
- rec:dca88970 attempt, open: Taxing each line separately (taxes.tax per line) and rounding per line…

## Code
- sym:7557 Repository (tallyho/repository.py:32-74)
  class Repository:
- sym:7559 Repository.save_product (tallyho/repository.py:38-39)
  def save_product(self, p: Product) -> None:
- sym:7562 Repository.save_customer (tallyho/repository.py:48-49)
- sym:7564 Repository.save_order (tallyho/repository.py:54-55)
- sym:7563 Repository.customer (tallyho/repository.py:51-52)
- sym:7566 Repository._order_from_record (tallyho/repository.py:61-70)
- sym:7568 Page (tallyho/store/base.py:10-14)
  class Page:
- sym:7558 Repository.__init__ (tallyho/repository.py:35-36)
- sym:7560 Repository.product (tallyho/repository.py:41-42)
- sym:7554 product_from_record (tallyho/repository.py:19-21)
- sym:7565 Repository.order (tallyho/repository.py:57-59)

---
tokens: 695/800
omitted 23 lower-ranked items (expand an id for detail):
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- rec:0959ffb4 attempt, open: CouponBook stores codes as code.upper() and get() looks them up with c…
- rec:22fb08cc attempt, open: list_page never returns more than max_page_size (100) records, whateve…
- rec:b33b0627 attempt, open: Currencies have different minor units (JPY 0 decimals, KWD 3). A fixed…
- rec:7d2086f3 decision, open: Event payloads carry money as integer minor units plus the currency co…
- … and 18 more
