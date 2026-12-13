# tallyho/repository.py

**av: recorded about `tallyho/repository.py`** (by other tasks)
- rec:72c74760 decision, open: Order ids are "o" plus a six-digit zero-padded sequence (o000001, o000002, ...): the store lists records in id order, so padded sequence ids keep listings chronological. No UUIDs.
  anchors: tallyho/repository.py:Repository
Full text: `av expand <id>`.
Check them against the code; correct wrong ones with `av record --supersedes <id>`.
# tallyho/models.py

**av: recorded about `tallyho/models.py`** (by other tasks)
- rec:56726f26 decision, open: Customer checks its email when it is built (check_email in __post_init__ raises ValidationError), so an existing Customer always has a valid email: build one and the check is done. (changed since recorded)
  anchors: tallyho/models.py:Customer
- rec:468ed8cd decision, open: Product slugs are the slugified SKU and name together: MUG-1 "Blue mug" -> "mug-1-blue-mug". Names alone collide (two SKUs called "Blue mug"), so the SKU always leads.
  anchors: tallyho/models.py:Product
Full text: `av expand <id>`.
