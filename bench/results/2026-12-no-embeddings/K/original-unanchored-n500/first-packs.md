# First packs: is the task's own lesson in them?

Noise notes: 500. Tasks: 10. No agent ran.

| task | records seeded | pack at task start | hook pack | records in hook pack | omitted | relevant files named | pre-read (file: lesson, records) | hook pack ms (median) |
|---|---|---|---|---|---|---|---|---|
| relay-coupon-remove | 510 | absent | absent | 0 | 0 | 1/1 | tallyho/pricing/coupons.py: no, 6 | 16.5 |
| relay-customer-region | 510 | absent | absent | 3 | 161 | 2/2 | tallyho/models.py: no, 6; tallyho/validate.py: no, 7 | 225.8 |
| relay-ledger-refund | 510 | absent | absent | 2 | 199 | 1/1 | tallyho/ledger.py: no, 6 | 271.0 |
| relay-line-taxes | 510 | absent | absent | 3 | 165 | 1/1 | tallyho/pricing/quote.py: no, 6 | 228.3 |
| relay-money-plain | 510 | absent | absent | 0 | 0 | 1/1 | tallyho/money.py: no, 7 | 17.0 |
| relay-order-ids | 510 | absent | absent | 0 | 0 | 1/1 | tallyho/repository.py: no, 7 | 14.8 |
| relay-product-slug | 510 | absent | absent | 0 | 0 | 1/1 | tallyho/models.py: no, 7 | 14.6 |
| relay-quote-split | 510 | absent | absent | 3 | 165 | 1/1 | tallyho/pricing/quote.py: no, 6 | 230.6 |
| relay-refund-event | 510 | absent | absent | 2 | 244 | 2/2 | tallyho/workflow.py: no, 7; tallyho/models.py: no, 7 | 338.3 |
| relay-store-count | 510 | absent | absent | 3 | 116 | 3/3 | tallyho/store/base.py: no, 7; tallyho/store/memory.py: no, 7; tallyho/store/jsonfile.py: no, 7 | 185.6 |

Lesson shown in the pack at task start: 0 of 10. In the hook pack: 0 of 10. In the hook pack or a pre-read answer: 0 of 10.

Lesson shown in full (the hook pack at the summary or full tier, or a pre-read answer): 0 of 10. Relevant files named in the hook pack: 14 of 14. Packs marked degraded: 0.

Semantic layer: off. Hook pack latency (5 timed requests per task): median 225.8 ms of the tasks' medians (10 tasks), slowest request 353.6 ms. Waited for embeddings before the hook pack: median 2 ms, longest 3 ms.
