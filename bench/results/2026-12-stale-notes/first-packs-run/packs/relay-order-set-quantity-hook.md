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
- rec:ee2c72fb decision, open: Event payloads carry money as integer minor units plus the currency co…

## Code
- sym:227 Order.add (tallyho/models.py:76-84)
- sym:224 OrderLine.subtotal (tallyho/models.py:59-60)
  def subtotal(self) -> Money:
- sym:225 Order (tallyho/models.py:64-111)
  class Order:
- sym:218 Product (tallyho/models.py:23-35)
- sym:222 OrderLine (tallyho/models.py:51-60)
- sym:230 Order.item_count (tallyho/models.py:97-98)
- sym:228 Order.remove (tallyho/models.py:86-91)
- sym:226 Order.currency (tallyho/models.py:73-74)
- sym:289 Repository._order_from_record (tallyho/repository.py:61-70)
- sym:283 Repository.product (tallyho/repository.py:41-42)

---
tokens: 715/800
omitted 52 lower-ranked items (expand an id for detail):
- tallyho/config.py
- tallyho/errors.py
- tallyho/events.py
- tallyho/ledger.py
- tallyho/money.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- rec:1a29271e decision, open: Order.remove(sku) does nothing when the order has no line for sku, so… (changed since recorded)
- rec:e54c5a29 attempt, open: Splitting Money by multiplying with 1/n (total.times(Decimal(1) / n))…
- rec:e60c9ce5 attempt, open: Currencies have different minor units (JPY 0 decimals, KWD 3). A fixed…
- … and 43 more
