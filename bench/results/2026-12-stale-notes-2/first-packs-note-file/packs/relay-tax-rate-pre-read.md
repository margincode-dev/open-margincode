# tallyho/pricing/quote.py


# tallyho/pricing/tax.py

**av: recorded about `tallyho/pricing/tax.py`** (by other tasks)
- rec:3e3f1a05 decision, open: TaxTable.rate(region) is the rate tax() charges, fallbacks included: a region with no rate of its own gets its country's (DE-BY gets DE's), else default. Ask it; no lookup of your own. (changed since recorded)
  anchors: tallyho/pricing/tax.py:TaxTable.rate
Full text: `av expand <id>`.
Check them against the code; correct wrong ones with `av record --supersedes <id>`.
