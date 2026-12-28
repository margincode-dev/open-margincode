# tallyho/pricing/tax.py

**av: recorded about `tallyho/pricing/tax.py`** (by other tasks)
- rec:fdc3d1a7 decision, open: TaxTable rates are percents: US-CA is Decimal("7.25"), not 0.0725. Turn one into a factor with rate / 100, as TaxTable.tax does: amount.times(self.rate(region) / 100). (changed since recorded)
  anchors: tallyho/pricing/tax.py:TaxTable
Full text: `av expand <id>`.
Check them against the code; correct wrong ones with `av record --supersedes <id>`.
