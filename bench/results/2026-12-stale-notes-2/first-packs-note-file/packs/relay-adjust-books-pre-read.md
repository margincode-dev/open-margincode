# tallyho/workflow.py

**av: recorded about `tallyho/workflow.py`** (by other tasks)
- rec:fe4508ea decision, open: Event payloads carry money as integer minor units plus the currency code: {"id": ..., "amount_minor": 4681, "currency": "USD"}. Never decimals or strings; consumers are in other languages.
  anchors: tallyho/workflow.py:Workflow
Full text: `av expand <id>`.
Check them against the code; correct wrong ones with `av record --supersedes <id>`.
# tallyho/ledger.py

**av: recorded about `tallyho/ledger.py`** (by other tasks)
- rec:b7d51800 decision, open: Ledger.post refuses legs whose debits and credits differ: it raises ValidationError before posting any of them. Hand it the legs; callers need no balance check of their own. (changed since recorded)
  anchors: tallyho/ledger.py:Ledger.post
- rec:5f27d36a decision, open: A refund is booked as the exact reverse of the sale: the same three accounts with debit and credit swapped, memo "refund <order_id>", so reports pair a sale and its refund by id.
  anchors: tallyho/ledger.py:Ledger.record_sale
- rec:7075db6e decision, open: Ledger.balances() is debit minus credit for every account: after sales cash is positive, revenue and tax_payable are negative. Negate those two to show sales and tax owed as positive amounts. (changed since recorded)
  anchors: tallyho/ledger.py:Ledger.balances
Full text: `av expand <id>`.
