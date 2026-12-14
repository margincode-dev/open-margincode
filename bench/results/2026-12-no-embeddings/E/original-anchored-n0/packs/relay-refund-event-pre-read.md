# tallyho/workflow.py


# tallyho/models.py

**av: recorded about `tallyho/models.py`** (by other tasks)
- rec:671dc75b decision, open: Product slugs are the slugified SKU and name together: MUG-1 "Blue mug" -> "mug-1-blue-mug". Names alone collide (two SKUs called "Blue mug"), so the SKU always leads.
  anchors: tallyho/models.py:Product
Full text: `av expand <id>`.
Check them against the code; correct wrong ones with `av record --supersedes <id>`.
