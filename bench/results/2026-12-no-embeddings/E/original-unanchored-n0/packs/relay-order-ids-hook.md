## Task
# relay-order-ids · relay-order-ids · open
Goal: Add `Repository.next_order_id()`, which returns the id to give a new order.
Workspace: /home/op/bench-work/nb-e/ws/bfp5586-relay-order-ids-av-1/relay-order-ids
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
- rec:6c28e45c decision, open: Order ids are "o" plus a six-digit zero-padded sequence (o000001, o000002, ...): the store lists records in id order, so padded sequence ids keep listings chronological. No UUIDs.
- rec:86d4876a attempt, open: list_page never returns more than max_page_size (100) records, whatever limit asks for, and iter_records/count_records only read its first page. Counting through them stops at 100.
- rec:b2b1ab8b attempt, open: Taxing each line separately (taxes.tax per line) and rounding per line…
- rec:17593b24 attempt, open: CouponBook stores codes as code.upper() and get() looks them up with c…

## Code
- sym:4245 Repository.order (tallyho/repository.py:57-59)
  def order(self, oid: str) -> Order:
- sym:4244 Repository.save_order (tallyho/repository.py:54-55)
- sym:4246 Repository._order_from_record (tallyho/repository.py:61-70)
- sym:4247 Repository.orders (tallyho/repository.py:72-74)
- sym:4237 Repository (tallyho/repository.py:32-74)
  class Repository:
- sym:4248 Page (tallyho/store/base.py:10-14)
- sym:4153 cmd_export (tallyho/cli.py:26-28)
- sym:4220 apply_discounts (tallyho/pricing/discounts.py:46-67)
- sym:4291 Workflow.ship (tallyho/workflow.py:46-47)
- sym:4182 Order (tallyho/models.py:64-109)

---
tokens: 697/800
omitted 12 lower-ranked items (expand an id for detail):
- rec:cec43a32 attempt, open: Splitting Money by multiplying with 1/n (total.times(Decimal(1) / n))…
- rec:4704886a attempt, open: Currencies have different minor units (JPY 0 decimals, KWD 3). A fixed…
- rec:40591b0d decision, open: Event payloads carry money as integer minor units plus the currency co…
- rec:6596915d decision, open: A refund is booked as the exact reverse of the sale: the same three ac…
- rec:0f4203bb decision, open: Product slugs are the slugified SKU and name together: MUG-1 "Blue mug…
- … and 7 more
