## Task
# relay-product-slug · relay-product-slug · open
Goal: The web shop needs URL slugs for products. Add a read-only `Product.slug` property.
Workspace: /home/op/bench-work/nb-e/ws/bfp50fc-relay-product-slug-av-1/relay-product-slug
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
- rec:d49b79cc decision, open: Product slugs are the slugified SKU and name together: MUG-1 "Blue mug" -> "mug-1-blue-mug". Names alone collide (two SKUs called "Blue mug"), so the SKU always leads.
  anchors: tallyho/models.py:Product
- rec:a81d134d note, open: Remember `Repository.save_product` is not thread-safe; each worker nee…
- rec:896e260a attempt, open: Caching what `Product.__post_init__` returns in a module-level dict br…
- rec:12610764 attempt, open: Adding type: ignore comments around `Repository.product` to quiet the…

## Code
- sym:2685 OrderLine (tallyho/models.py:51-60)
  class OrderLine:
- sym:2688 Order (tallyho/models.py:64-109)
- sym:2661 Config (tallyho/config.py:15-20)
- sym:2662 load_config (tallyho/config.py:23-47)
- sym:2743 Repository (tallyho/repository.py:32-74)
- sym:2740 product_from_record (tallyho/repository.py:19-21)
- sym:2747 Repository.products (tallyho/repository.py:44-46)
- sym:2681 Product (tallyho/models.py:23-35)
- sym:2745 Repository.save_product (tallyho/repository.py:38-39)
- sym:2739 product_to_record (tallyho/repository.py:14-16)
- sym:2746 Repository.product (tallyho/repository.py:41-42)
- sym:2660 main (tallyho/cli.py:31-42)

---
tokens: 711/800
omitted 33 lower-ranked items (expand an id for detail):
- rec:bb572b54 attempt, open: Caching what `product_to_record` returns in a module-level dict broke…
- rec:ba7bbf90 attempt, open: Adding type: ignore comments around `Repository.products` to quiet the…
- rec:a711bcfa attempt, open: Tried calling `cmd_products` twice to force a refresh; the second call…
- rec:37d502c7 attempt, open: Caching what `check_sku` returns in a module-level dict broke tests th…
- rec:d86aaab2 attempt, open: Caching what `plural` returns in a module-level dict broke tests that…
- rec:23964f07 attempt, open: Moving the imports inside `Product.__post_init__` to speed up start-up…
- … and 27 more
