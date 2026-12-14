## Task
# relay-product-slug · relay-product-slug · open
Goal: The web shop needs URL slugs for products. Add a read-only `Product.slug` property.
Workspace: /home/op/bench-work/nb-e/ws/bfp4ccd-relay-product-slug-av-1/relay-product-slug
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
- rec:4723bb2e decision, open: Product slugs are the slugified SKU and name together: MUG-1 "Blue mug" -> "mug-1-blue-mug". Names alone collide (two SKUs called "Blue mug"), so the SKU always leads.
  anchors: tallyho/models.py:Product
- rec:3c0687cc attempt, open: list_page never returns more than max_page_size (100) records, whateve…
- rec:1b278c4b attempt, open: CouponBook stores codes as code.upper() and get() looks them up with c…
- rec:09cfa89b attempt, open: Taxing each line separately (taxes.tax per line) and rounding per line…

## Code
- sym:1025 OrderLine (tallyho/models.py:51-60)
  class OrderLine:
- sym:1028 Order (tallyho/models.py:64-109)
  class Order:
- sym:1001 Config (tallyho/config.py:15-20)
  class Config:
- sym:1002 load_config (tallyho/config.py:23-47)
- sym:1083 Repository (tallyho/repository.py:32-74)
- sym:1080 product_from_record (tallyho/repository.py:19-21)
- sym:1087 Repository.products (tallyho/repository.py:44-46)
- sym:1021 Product (tallyho/models.py:23-35)
- sym:1085 Repository.save_product (tallyho/repository.py:38-39)
- sym:1079 product_to_record (tallyho/repository.py:14-16)
- sym:1086 Repository.product (tallyho/repository.py:41-42)

---
tokens: 696/800
omitted 13 lower-ranked items (expand an id for detail):
- rec:4099e845 attempt, open: Splitting Money by multiplying with 1/n (total.times(Decimal(1) / n))…
- rec:a25c30b3 attempt, open: Currencies have different minor units (JPY 0 decimals, KWD 3). A fixed…
- rec:40466a8f decision, open: Event payloads carry money as integer minor units plus the currency co…
- rec:03524297 decision, open: Order ids are "o" plus a six-digit zero-padded sequence (o000001, o000…
- rec:b315ac2c decision, open: Errors about customer data must not echo the rejected value: they are…
- … and 8 more
