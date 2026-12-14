## Task
# relay-product-slug · relay-product-slug · open
Goal: The web storefront needs URL-friendly handles for catalogue items. Give each catalogue item a read-only property that holds its handle.
Workspace: /home/op/bench-work/nb-e/ws/bfp66f5-relay-product-slug-av-1/relay-product-slug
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
- rec:4515900c attempt, open: list_page never returns more than max_page_size (100) records, whatever limit asks for, and iter_records/count_records only read its first page. Counting through them stops at 100.
- rec:1226b38c attempt, open: CouponBook stores codes as code.upper() and get() looks them up with code.strip().upper(). Indexing _by_code with the code as typed misses ' save10 ' or 'save10'.
- rec:c0d11391 attempt, open: Taxing each line separately (taxes.tax per line) and rounding per line…
- rec:f0779430 attempt, open: Splitting Money by multiplying with 1/n (total.times(Decimal(1) / n))…

## Code
- sym:10962 load_config (tallyho/config.py:23-47)
- sym:10988 Order (tallyho/models.py:64-109)
- sym:10958 cmd_products (tallyho/cli.py:20-23)
- sym:10993 Order.item_count (tallyho/models.py:95-96)
- sym:11034 ORDER_COLUMNS (tallyho/report/csv_export.py:8-8)
- sym:11047 Repository.products (tallyho/repository.py:44-46)
- sym:11039 product_to_record (tallyho/repository.py:14-16)
- sym:10985 OrderLine (tallyho/models.py:51-60)
- sym:11040 product_from_record (tallyho/repository.py:19-21)
- sym:10978 Ledger.balances (tallyho/ledger.py:46-50)
- sym:11043 Repository (tallyho/repository.py:32-74)

---
tokens: 697/800
omitted 16 lower-ranked items (expand an id for detail):
- rec:dec40d40 attempt, open: Currencies have different minor units (JPY 0 decimals, KWD 3). A fixed…
- rec:58ca6fd3 decision, open: Order ids are "o" plus a six-digit zero-padded sequence (o000001, o000…
- rec:f166d200 decision, open: Product slugs are the slugified SKU and name together: MUG-1 "Blue mug…
- rec:dc578545 decision, open: Event payloads carry money as integer minor units plus the currency co…
- rec:f8a94420 decision, open: A refund is booked as the exact reverse of the sale: the same three ac…
- … and 11 more
