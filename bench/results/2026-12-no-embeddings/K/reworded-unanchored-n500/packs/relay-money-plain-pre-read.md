# tallyho/money.py

**av: recorded about `tallyho/money.py`** (by other tasks)
- rec:f5d4d62f note, open: `Money` reads files as UTF-8 explicitly; the platform default encoding differs on the Windows build agents.
  anchors: tallyho/money.py:Money
- rec:c3da96d1 note, open: The `money` module reads files as UTF-8 explicitly; the platform default encoding differs on the Windows build agents.
  anchors: tallyho/money.py
- rec:aa6be6dd attempt, open: Caching what `Money.__str__` returns in a module-level dict broke tests that expect a fresh value per case.
  anchors: tallyho/money.py:Money.__str__
- rec:1d32a9ea attempt, open: Caching what `Money.__neg__` returns in a module-level dict broke tests that expect a fresh value per case.
  anchors: tallyho/money.py:Money.__neg__
- rec:5f476164 attempt, open: Caching what `Money.__sub__` returns in a module-level dict broke tests that expect a fresh value per case.
  anchors: tallyho/money.py:Money.__sub__
- rec:6db7ac3e note, open: Remember `Money.zero` is not thread-safe; each worker needs its own instance or an external lock.
  anchors: tallyho/money.py:Money.zero
- rec:38f5ca32 attempt, open: Wrapping `Money.allocate` in a bare try/except with a retry loop hid the real error and made the suite hang on the second pass.
  anchors: tallyho/money.py:Money.allocate
Full text: `av expand <id>`.
Check them against the code; correct wrong ones with `av record --supersedes <id>`.
