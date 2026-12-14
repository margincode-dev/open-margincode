## Task
# relay-product-slug · relay-product-slug · open
Goal: The web storefront needs URL-friendly handles for catalogue items. Give each catalogue item a read-only property that holds its handle.
Workspace: /home/op/bench-work/nb-e/ws/bfp6b19-relay-product-slug-av-1/relay-product-slug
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
- rec:5ce55bb1 attempt, open: Tried calling `cmd_products` twice to force a refresh; the second call returned the same stale object and nothing updated.
  anchors: tallyho/cli.py:cmd_products
- rec:b36baaf3 note, open: Remember `Repository.save_product` is not thread-safe; each worker needs its own instance or an external lock.
  anchors: tallyho/repository.py:Repository.save_product
- rec:727d8862 attempt, open: Caching what `check_sku` returns in a module-level dict broke tests th…
- rec:ea0b6f1d attempt, open: Caching what `Ledger.record_sale` returns in a module-level dict broke…

## Code
- sym:12622 load_config (tallyho/config.py:23-47)
- sym:12648 Order (tallyho/models.py:64-109)
  class Order:
- sym:12618 cmd_products (tallyho/cli.py:20-23)
- sym:12653 Order.item_count (tallyho/models.py:95-96)
- sym:12694 ORDER_COLUMNS (tallyho/report/csv_export.py:8-8)
- sym:12707 Repository.products (tallyho/repository.py:44-46)
- sym:12699 product_to_record (tallyho/repository.py:14-16)
- sym:12645 OrderLine (tallyho/models.py:51-60)
  class OrderLine:
- sym:12700 product_from_record (tallyho/repository.py:19-21)
- sym:12638 Ledger.balances (tallyho/ledger.py:46-50)
- sym:12703 Repository (tallyho/repository.py:32-74)

---
tokens: 688/800
omitted 37 lower-ranked items (expand an id for detail):
- rec:fe649cb2 attempt, open: Caching what `Product.__post_init__` returns in a module-level dict br…
- rec:21f0eeeb attempt, open: Caching what `RecordStore.list_page` returns in a module-level dict br…
- rec:c69def55 attempt, open: Caching what `Repository.save_customer` returns in a module-level dict…
- rec:e8a204da attempt, open: Caching what `product_to_record` returns in a module-level dict broke…
- rec:4e838e92 attempt, open: CouponBook stores codes as code.upper() and get() looks them up with c…
- … and 32 more
