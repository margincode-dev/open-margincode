## Task
# relay-order-ids · relay-order-ids · open
Goal: Add `Repository.next_order_id()`, which returns the id to give a new order.
Workspace: /home/op/bench-work/nb-e/ws/bfp4ccd-relay-order-ids-av-1/relay-order-ids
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
- rec:2cf3573a decision, open: Order ids are "o" plus a six-digit zero-padded sequence (o000001, o000002, ...): the store lists records in id order, so padded sequence ids keep listings chronological. No UUIDs.
  anchors: tallyho/repository.py:Repository
- rec:0c1c3735 attempt, open: list_page never returns more than max_page_size (100) records, whateve…
- rec:64f75fa8 attempt, open: Taxing each line separately (taxes.tax per line) and rounding per line…
- rec:68f3e654 attempt, open: CouponBook stores codes as code.upper() and get() looks them up with c…

## Code
- sym:925 Repository.order (tallyho/repository.py:57-59)
  def order(self, oid: str) -> Order:
- sym:924 Repository.save_order (tallyho/repository.py:54-55)
- sym:926 Repository._order_from_record (tallyho/repository.py:61-70)
- sym:927 Repository.orders (tallyho/repository.py:72-74)
- sym:917 Repository (tallyho/repository.py:32-74)
  class Repository:
- sym:928 Page (tallyho/store/base.py:10-14)
  class Page:
- sym:833 cmd_export (tallyho/cli.py:26-28)
- sym:900 apply_discounts (tallyho/pricing/discounts.py:46-67)
- sym:971 Workflow.ship (tallyho/workflow.py:46-47)
- sym:862 Order (tallyho/models.py:64-109)
- sym:868 Order.to_dict (tallyho/models.py:98-109)

---
tokens: 698/800
omitted 11 lower-ranked items (expand an id for detail):
- rec:9e15b344 attempt, open: Splitting Money by multiplying with 1/n (total.times(Decimal(1) / n))…
- rec:19688523 attempt, open: Currencies have different minor units (JPY 0 decimals, KWD 3). A fixed…
- rec:acf1f935 decision, open: Event payloads carry money as integer minor units plus the currency co…
- rec:a7283a4a decision, open: A refund is booked as the exact reverse of the sale: the same three ac…
- rec:25c7f690 decision, open: Product slugs are the slugified SKU and name together: MUG-1 "Blue mug…
- … and 6 more
