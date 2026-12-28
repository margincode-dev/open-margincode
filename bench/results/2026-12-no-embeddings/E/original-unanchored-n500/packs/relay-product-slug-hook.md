## Task
# relay-product-slug · relay-product-slug · open
Goal: The web shop needs URL slugs for products. Add a read-only `Product.slug` property.
Workspace: /home/op/bench-work/nb-e/ws/bfp59a9-relay-product-slug-av-1/relay-product-slug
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
- rec:0f0729a4 decision, open: Product slugs are the slugified SKU and name together: MUG-1 "Blue mug" -> "mug-1-blue-mug". Names alone collide (two SKUs called "Blue mug"), so the SKU always leads.
- rec:8637838a note, open: Remember `Repository.save_product` is not thread-safe; each worker needs its own instance or an external lock.
  anchors: tallyho/repository.py:Repository.save_product
- rec:af2630d2 attempt, open: Caching what `Product.__post_init__` returns in a module-level dict br…
- rec:29238af9 attempt, open: Adding type: ignore comments around `Repository.product` to quiet the…

## Code
- sym:6005 OrderLine (tallyho/models.py:51-60)
  class OrderLine:
- sym:6008 Order (tallyho/models.py:64-109)
  class Order:
- sym:5981 Config (tallyho/config.py:15-20)
- sym:5982 load_config (tallyho/config.py:23-47)
- sym:6063 Repository (tallyho/repository.py:32-74)
- sym:6060 product_from_record (tallyho/repository.py:19-21)
- sym:6067 Repository.products (tallyho/repository.py:44-46)
- sym:6001 Product (tallyho/models.py:23-35)
- sym:6065 Repository.save_product (tallyho/repository.py:38-39)
- sym:6059 product_to_record (tallyho/repository.py:14-16)
- sym:6066 Repository.product (tallyho/repository.py:41-42)

---
tokens: 711/800
omitted 34 lower-ranked items (expand an id for detail):
- rec:e536b58c attempt, open: Caching what `product_to_record` returns in a module-level dict broke…
- rec:7587853e attempt, open: Adding type: ignore comments around `Repository.products` to quiet the…
- rec:52d61b11 attempt, open: Tried calling `cmd_products` twice to force a refresh; the second call…
- rec:9376b421 attempt, open: Caching what `check_sku` returns in a module-level dict broke tests th…
- rec:2ecd8bad attempt, open: Caching what `plural` returns in a module-level dict broke tests that…
- rec:082a6985 attempt, open: Moving the imports inside `Product.__post_init__` to speed up start-up…
- … and 28 more
