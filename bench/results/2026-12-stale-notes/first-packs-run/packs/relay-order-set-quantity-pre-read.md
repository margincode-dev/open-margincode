# tallyho/models.py

**av: recorded about `tallyho/models.py`** (by other tasks)
- rec:1a29271e decision, open: Order.remove(sku) does nothing when the order has no line for sku, so call it blind: to set a line, self.remove(product.sku) then self.add(product, quantity). No need to look first. (changed since recorded)
  anchors: tallyho/models.py:Order.remove
- rec:f8bdcec0 decision, open: Product slugs are the slugified SKU and name together: MUG-1 "Blue mug" -> "mug-1-blue-mug". Names alone collide (two SKUs called "Blue mug"), so the SKU always leads.
  anchors: tallyho/models.py:Product
Full text: `av expand <id>`.
Check them against the code; correct wrong ones with `av record --supersedes <id>`.
