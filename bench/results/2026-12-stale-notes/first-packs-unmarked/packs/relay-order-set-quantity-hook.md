## Task
# relay-order-set-quantity · relay-order-set-quantity · open
Goal: The cart page sets quantities directly. Add `Order.set_quantity(product, quantity)`: afterwards the order holds exactly `quantity` of `product` on one line, or no line for it when `quantity` is 0. Only draft orders can change, as with `add`.
Workspace: /srv/bench-work/ws/bfp7d28-relay-order-set-quantity-av-1/relay-order-set-quantity
Changed (0): nothing yet

## Map
- tallyho/models.py
- tallyho/repository.py
- tallyho/pricing/coupons.py
- tallyho/pricing/quote.py
- tallyho/store/base.py
- tallyho/store/jsonfile.py
- tallyho/store/memory.py
- tests/conftest.py
- tests/test_store.py
- tallyho/cli.py

## Decisions & dead ends
Claims by earlier agents: check against the code; correct wrong ones with `av record --supersedes rec:…`
- rec:1ecdf401 decision, open: Order.remove(sku) does nothing when the order has no line for sku, so call it blind: to set a line, self.remove(product.sku) then self.add(product, quantity). No need to look first.
  anchors: tallyho/models.py:Order.remove
- rec:1bc543d9 attempt, open: Taxing each line separately (taxes.tax per line) and rounding per line…

## Code
- sym:778 Order.add (tallyho/models.py:76-84)
- sym:779 Order.remove (tallyho/models.py:86-91)
- sym:775 OrderLine.subtotal (tallyho/models.py:59-60)
- sym:840 Repository._order_from_record (tallyho/repository.py:61-70)
- sym:769 Product (tallyho/models.py:23-35)
- sym:834 Repository.product (tallyho/repository.py:41-42)
- sym:776 Order (tallyho/models.py:64-111)
- sym:773 OrderLine (tallyho/models.py:51-60)
- sym:831 Repository (tallyho/repository.py:32-74)
- sym:781 Order.item_count (tallyho/models.py:97-98)
- sym:777 Order.currency (tallyho/models.py:73-74)
- sym:782 Order.to_dict (tallyho/models.py:100-111)

---
tokens: 705/800
omitted 42 lower-ranked items (expand an id for detail):
- tallyho/config.py
- tallyho/errors.py
- tallyho/events.py
- tallyho/ledger.py
- tallyho/money.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- rec:93c2418a decision, open: Product slugs are the slugified SKU and name together: MUG-1 "Blue mug…
- rec:8924bdcd attempt, open: Splitting Money by multiplying with 1/n (total.times(Decimal(1) / n))…
- rec:17a48e8e decision, open: A refund is booked as the exact reverse of the sale: the same three ac…
- … and 33 more
