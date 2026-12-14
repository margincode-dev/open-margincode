## Task
# relay-order-ids · relay-order-ids · open
Goal: Add a `Repository` method that gives the identifier to hand out for the next purchase.
Workspace: /home/op/bench-work/nb-e/ws/bfp66f5-relay-order-ids-av-1/relay-order-ids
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
- rec:c3aa0881 attempt, open: Splitting Money by multiplying with 1/n (total.times(Decimal(1) / n)) drops or adds cents, so the parts stop adding up to the total. Money.allocate(n) splits exactly.
- rec:9524ba11 decision, open: Order ids are "o" plus a six-digit zero-padded sequence (o000001, o000002, ...): the store lists records in id order, so padded sequence ids keep listings chronological. No UUIDs.
- rec:bdf998cc attempt, open: Taxing each line separately (taxes.tax per line) and rounding per line…
- rec:54777540 intent, open: Earlier work on this code

## Code
- sym:10877 Repository (tallyho/repository.py:32-74)
- sym:10879 Repository.save_product (tallyho/repository.py:38-39)
- sym:10882 Repository.save_customer (tallyho/repository.py:48-49)
- sym:10884 Repository.save_order (tallyho/repository.py:54-55)
- sym:10883 Repository.customer (tallyho/repository.py:51-52)
- sym:10886 Repository._order_from_record (tallyho/repository.py:61-70)
- sym:10888 Page (tallyho/store/base.py:10-14)
- sym:10878 Repository.__init__ (tallyho/repository.py:35-36)
- sym:10880 Repository.product (tallyho/repository.py:41-42)
- sym:10874 product_from_record (tallyho/repository.py:19-21)
- sym:10950 store (tests/test_store.py:8-9)

---
tokens: 696/800
omitted 22 lower-ranked items (expand an id for detail):
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- rec:d82dd44d attempt, open: CouponBook stores codes as code.upper() and get() looks them up with c…
- rec:ec8269a7 attempt, open: list_page never returns more than max_page_size (100) records, whateve…
- rec:f0b35a35 attempt, open: Currencies have different minor units (JPY 0 decimals, KWD 3). A fixed…
- rec:5c567c00 decision, open: Event payloads carry money as integer minor units plus the currency co…
- … and 17 more
