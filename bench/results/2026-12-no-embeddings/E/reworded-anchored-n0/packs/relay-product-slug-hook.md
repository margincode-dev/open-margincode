## Task
# relay-product-slug · relay-product-slug · open
Goal: The web storefront needs URL-friendly handles for catalogue items. Give each catalogue item a read-only property that holds its handle.
Workspace: /home/op/bench-work/nb-e/ws/bfp5e2c-relay-product-slug-av-1/relay-product-slug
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
- rec:ca6a5f44 attempt, open: list_page never returns more than max_page_size (100) records, whatever limit asks for, and iter_records/count_records only read its first page. Counting through them stops at 100.
  anchors: tallyho/store/base.py:RecordStore.list_page
- rec:60f9198e attempt, open: CouponBook stores codes as code.upper() and get() looks them up with c…
- rec:edddd0d6 attempt, open: Taxing each line separately (taxes.tax per line) and rounding per line…
- rec:158218f9 attempt, open: Splitting Money by multiplying with 1/n (total.times(Decimal(1) / n))…

## Code
- sym:7642 load_config (tallyho/config.py:23-47)
  def load_config(path: str | Path) -> Config:
- sym:7668 Order (tallyho/models.py:64-109)
  class Order:
- sym:7638 cmd_products (tallyho/cli.py:20-23)
- sym:7673 Order.item_count (tallyho/models.py:95-96)
- sym:7714 ORDER_COLUMNS (tallyho/report/csv_export.py:8-8)
- sym:7727 Repository.products (tallyho/repository.py:44-46)
- sym:7719 product_to_record (tallyho/repository.py:14-16)
- sym:7665 OrderLine (tallyho/models.py:51-60)
  class OrderLine:
- sym:7720 product_from_record (tallyho/repository.py:19-21)
- sym:7658 Ledger.balances (tallyho/ledger.py:46-50)

---
tokens: 700/800
omitted 17 lower-ranked items (expand an id for detail):
- rec:27b959bb attempt, open: Currencies have different minor units (JPY 0 decimals, KWD 3). A fixed…
- rec:60ef7c63 decision, open: Order ids are "o" plus a six-digit zero-padded sequence (o000001, o000…
- rec:aad196e3 decision, open: Product slugs are the slugified SKU and name together: MUG-1 "Blue mug…
- rec:4bbb38b1 decision, open: Event payloads carry money as integer minor units plus the currency co…
- rec:c487c182 decision, open: A refund is booked as the exact reverse of the sale: the same three ac…
- … and 12 more
