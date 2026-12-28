# tallyho/money.py

**av: recorded about `tallyho/money.py`** (by other tasks)
- rec:ecccc8ff attempt, open: Currencies have different minor units (JPY 0 decimals, KWD 3). A fixed :.2f or minor/100 prints 1200 yen as 12.00 and drops a KWD digit. Take the decimals from _exponent(currency).
  anchors: tallyho/money.py:Money.format
- rec:fe58ad3d attempt, open: Splitting Money by multiplying with 1/n (total.times(Decimal(1) / n)) drops or adds cents, so the parts stop adding up to the total. Money.allocate(n) splits exactly.
  anchors: tallyho/money.py:Money.allocate
Full text: `av expand <id>`.
Check them against the code; correct wrong ones with `av record --supersedes <id>`.
