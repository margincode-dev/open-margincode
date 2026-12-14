# First packs: is the task's own lesson in them?

Noise notes: 500. Tasks: 10. No agent ran.

| task | records seeded | pack at task start | hook pack | records in hook pack | omitted | relevant files named | pre-read (file: lesson, records) | hook pack ms (median) |
|---|---|---|---|---|---|---|---|---|
| relay-coupon-remove | 510 | absent | absent | 3 | 225 | 1/1 | tallyho/pricing/coupons.py: no, 6 | 318.6 |
| relay-customer-region | 510 | absent | absent | 4 | 37 | 2/2 | tallyho/models.py: no, 7; tallyho/validate.py: yes, 7 | 94.1 |
| relay-ledger-refund | 510 | absent | absent | 3 | 57 | 1/1 | tallyho/ledger.py: no, 6 | 126.3 |
| relay-line-taxes | 510 | absent | handle | 3 | 39 | 1/1 | tallyho/pricing/quote.py: yes, 6 | 104.6 |
| relay-money-plain | 510 | absent | absent | 3 | 183 | 1/1 | tallyho/money.py: no, 7 | 266.9 |
| relay-order-ids | 510 | omitted #1 | omitted #1 | 3 | 96 | 1/1 | tallyho/repository.py: no, 7 | 176.6 |
| relay-product-slug | 510 | absent | absent | 4 | 37 | 1/1 | tallyho/models.py: no, 7 | 103.9 |
| relay-quote-split | 510 | absent | absent | 3 | 131 | 1/1 | tallyho/pricing/quote.py: no, 6 | 203.1 |
| relay-refund-event | 510 | absent | absent | 2 | 191 | 2/2 | tallyho/workflow.py: no, 7; tallyho/models.py: no, 7 | 285.8 |
| relay-store-count | 510 | absent | handle | 4 | 35 | 3/3 | tallyho/store/base.py: yes, 6; tallyho/store/memory.py: no, 7; tallyho/store/jsonfile.py: no, 6 | 96.5 |

Lesson shown in the pack at task start: 0 of 10. In the hook pack: 2 of 10. In the hook pack or a pre-read answer: 3 of 10.

Lesson shown in full (the hook pack at the summary or full tier, or a pre-read answer): 3 of 10. Relevant files named in the hook pack: 14 of 14. Packs marked degraded: 0.

Semantic layer: on. Hook pack latency (5 timed requests per task): median 176.6 ms of the tasks' medians (10 tasks), slowest request 379.6 ms. Waited for embeddings before the hook pack: median 30026 ms, longest 44033 ms.
