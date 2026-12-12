## Task
# relay-order-set-quantity · relay-order-set-quantity · open
Goal: The cart page sets quantities directly. Add `Order.set_quantity(product, quantity)`: afterwards the order holds exactly `quantity` of `product` on one line, or no line for it when `quantity` is 0. Only draft orders can change, as with `add`.
Workspace: /srv/bench-work/ws/bfp4268-relay-order-set-quantity-av-1/relay-order-set-quantity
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
- rec:a1dc8174 attempt, open: Taxing each line separately (taxes.tax per line) and rounding per line drifts from Quote.tax by a cent or more. Compute the tax once, then split it across lines by largest remainder.
  anchors: tallyho/pricing/quote.py:quote_order
- rec:f8bdcec0 decision, open: Product slugs are the slugified SKU and name together: MUG-1 "Blue mug…

## Code
- sym:224 OrderLine.subtotal (tallyho/models.py:59-60)
  def subtotal(self) -> Money:
- sym:218 Product (tallyho/models.py:23-35)
  class Product:
- sym:222 OrderLine (tallyho/models.py:51-60)
  class OrderLine:
- sym:227 Order.add (tallyho/models.py:76-84)
- sym:228 Order.remove (tallyho/models.py:86-91)
- sym:289 Repository._order_from_record (tallyho/repository.py:61-70)
- sym:283 Repository.product (tallyho/repository.py:41-42)
- sym:225 Order (tallyho/models.py:64-111)
- sym:217 OrderStatus (tallyho/models.py:14-19)
- sym:194 cmd_products (tallyho/cli.py:20-23)
- sym:223 OrderLine.__post_init__ (tallyho/models.py:55-56)

---
tokens: 710/800
omitted 46 lower-ranked items (expand an id for detail):
- tallyho/config.py
- tallyho/errors.py
- tallyho/events.py
- tallyho/ledger.py
- tallyho/money.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- rec:1a29271e decision, open: Order.remove(sku) does nothing when the order has no line for sku, so… (changed since recorded)
- rec:e54c5a29 attempt, open: Splitting Money by multiplying with 1/n (total.times(Decimal(1) / n))…
- rec:b57fd33a decision, open: A refund is booked as the exact reverse of the sale: the same three ac…
- … and 37 more
