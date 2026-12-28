# tallyho/money.py

**av: recorded about `tallyho/money.py`** (by other tasks)
- rec:13b334dd note, open: `Money` reads files as UTF-8 explicitly; the platform default encoding differs on the Windows build agents.
  anchors: tallyho/money.py:Money
- rec:adc45d2e note, open: The `money` module reads files as UTF-8 explicitly; the platform default encoding differs on the Windows build agents.
  anchors: tallyho/money.py
- rec:0bdd3c41 attempt, open: Caching what `Money.__str__` returns in a module-level dict broke tests that expect a fresh value per case.
  anchors: tallyho/money.py:Money.__str__
- rec:5855e2d5 attempt, open: Caching what `Money.__neg__` returns in a module-level dict broke tests that expect a fresh value per case.
  anchors: tallyho/money.py:Money.__neg__
- rec:3b40d1f9 attempt, open: Caching what `Money.__sub__` returns in a module-level dict broke tests that expect a fresh value per case.
  anchors: tallyho/money.py:Money.__sub__
- rec:6fc9a782 note, open: Remember `Money.zero` is not thread-safe; each worker needs its own instance or an external lock.
  anchors: tallyho/money.py:Money.zero
- rec:1d4ed8ed attempt, open: Wrapping `Money.allocate` in a bare try/except with a retry loop hid the real error and made the suite hang on the second pass.
  anchors: tallyho/money.py:Money.allocate
Full text: `av expand <id>`.
Check them against the code; correct wrong ones with `av record --supersedes <id>`.
