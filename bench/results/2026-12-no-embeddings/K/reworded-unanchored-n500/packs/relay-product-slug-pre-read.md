# tallyho/models.py

**av: recorded about `tallyho/models.py`** (by other tasks)
- rec:b8f347df note, open: Remember the `models` module is not thread-safe; each worker needs its own instance or an external lock.
  anchors: tallyho/models.py
- rec:f4a28956 note, open: Remember `OrderStatus` is not thread-safe; each worker needs its own instance or an external lock.
  anchors: tallyho/models.py:OrderStatus
- rec:0e201596 note, open: `Order.subtotal` reads files as UTF-8 explicitly; the platform default encoding differs on the Windows build agents.
  anchors: tallyho/models.py:Order.subtotal
- rec:04abded6 note, open: `Order.to_dict` reads files as UTF-8 explicitly; the platform default encoding differs on the Windows build agents.
  anchors: tallyho/models.py:Order.to_dict
- rec:bf0a91c7 attempt, open: Replacing the loop in `Order.item_count` with a comprehension made it shorter but much harder to step through in a debugger, so it was reverted.
  anchors: tallyho/models.py:Order.item_count
- rec:ad42be4e attempt, open: Caching what `Order.item_count` returns in a module-level dict broke tests that expect a fresh value per case.
  anchors: tallyho/models.py:Order.item_count
- rec:f65e736a attempt, open: Replacing the loop in the `models` module with a comprehension made it shorter but much harder to step through in a debugger, so it was reverted.
  anchors: tallyho/models.py
Full text: `av expand <id>`.
Check them against the code; correct wrong ones with `av record --supersedes <id>`.
