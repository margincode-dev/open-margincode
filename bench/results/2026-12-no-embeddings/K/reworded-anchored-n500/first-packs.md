# First packs: is the task's own lesson in them?

Noise notes: 500. Tasks: 10. No agent ran.

| task | records seeded | pack at task start | hook pack | records in hook pack | omitted | relevant files named | pre-read (file: lesson, records) | hook pack ms (median) |
|---|---|---|---|---|---|---|---|---|
| relay-coupon-remove | 510 | absent | absent | 3 | 190 | 1/1 | tallyho/pricing/coupons.py: no, 6 | 259.5 |
| relay-customer-region | 510 | absent | absent | 0 | 0 | 1/2 | tallyho/models.py: no, 7; tallyho/validate.py: no, 7 | 16.1 |
| relay-ledger-refund | 510 | absent | absent | 3 | 36 | 1/1 | tallyho/ledger.py: no, 7 | 76.0 |
| relay-line-taxes | 510 | absent | absent | 0 | 0 | 1/1 | tallyho/pricing/quote.py: no, 7 | 14.8 |
| relay-money-plain | 510 | absent | absent | 3 | 175 | 1/1 | tallyho/money.py: no, 7 | 243.4 |
| relay-order-ids | 510 | omitted #1 | omitted #1 | 3 | 84 | 1/1 | tallyho/repository.py: no, 7 | 141.2 |
| relay-product-slug | 510 | absent | absent | 0 | 0 | 1/1 | tallyho/models.py: no, 7 | 15.2 |
| relay-quote-split | 510 | absent | absent | 3 | 113 | 1/1 | tallyho/pricing/quote.py: no, 7 | 163.5 |
| relay-refund-event | 510 | absent | absent | 2 | 169 | 2/2 | tallyho/workflow.py: no, 7; tallyho/models.py: no, 7 | 233.9 |
| relay-store-count | 510 | absent | absent | 0 | 0 | 2/3 | tallyho/store/base.py: no, 6; tallyho/store/memory.py: no, 7; tallyho/store/jsonfile.py: no, 6 | 15.2 |

Lesson shown in the pack at task start: 0 of 10. In the hook pack: 0 of 10. In the hook pack or a pre-read answer: 0 of 10.

Lesson shown in full (the hook pack at the summary or full tier, or a pre-read answer): 0 of 10. Relevant files named in the hook pack: 12 of 14. Packs marked degraded: 0.

Semantic layer: off. Hook pack latency (5 timed requests per task): median 141.2 ms of the tasks' medians (10 tasks), slowest request 262.5 ms. Waited for embeddings before the hook pack: median 4 ms, longest 5 ms.
