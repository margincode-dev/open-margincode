# tallyho/report/csv_export.py


# tallyho/ledger.py

**av: recorded about `tallyho/ledger.py`** (by other tasks)
- rec:ed8d0972 decision, open: Ledger.balances() is debit minus credit for every account: after sales cash is positive, revenue and tax_payable are negative. Negate those two to show sales and tax owed as positive amounts. (changed since recorded)
  anchors: tallyho/ledger.py:Ledger.balances
- rec:dd33585f decision, open: A refund is booked as the exact reverse of the sale: the same three accounts with debit and credit swapped, memo "refund <order_id>", so reports pair a sale and its refund by id.
  anchors: tallyho/ledger.py:Ledger.record_sale
- rec:6d202247 decision, open: Ledger.post refuses legs whose debits and credits differ: it raises ValidationError before posting any of them. Hand it the legs; callers need no balance check of their own. (changed since recorded)
  anchors: tallyho/ledger.py:Ledger.post
Full text: `av expand <id>`.
Check them against the code; correct wrong ones with `av record --supersedes <id>`.
