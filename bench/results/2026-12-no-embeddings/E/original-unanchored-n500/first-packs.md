# First packs: is the task's own lesson in them?

Noise notes: 500. Tasks: 10. No agent ran.

| task | records seeded | pack at task start | hook pack | records in hook pack | omitted | relevant files named | pre-read (file: lesson, records) | hook pack ms (median) |
|---|---|---|---|---|---|---|---|---|
| relay-coupon-remove | 510 | absent | handle | 4 | 33 | 1/1 | tallyho/pricing/coupons.py: no, 6 | 104.7 |
| relay-customer-region | 510 | absent | summary | 3 | 186 | 2/2 | tallyho/models.py: no, 7; tallyho/validate.py: no, 8 | 270.5 |
| relay-ledger-refund | 510 | absent | summary | 3 | 212 | 1/1 | tallyho/ledger.py: no, 6 | 307.8 |
| relay-line-taxes | 510 | absent | summary | 3 | 176 | 1/1 | tallyho/pricing/quote.py: no, 6 | 253.2 |
| relay-money-plain | 510 | absent | summary | 4 | 34 | 1/1 | tallyho/money.py: no, 7 | 88.2 |
| relay-order-ids | 510 | absent | absent | 4 | 32 | 1/1 | tallyho/repository.py: no, 6 | 100.6 |
| relay-product-slug | 510 | absent | summary | 4 | 34 | 1/1 | tallyho/models.py: no, 7 | 103.8 |
| relay-quote-split | 510 | absent | summary | 2 | 182 | 1/1 | tallyho/pricing/quote.py: no, 6 | 263.6 |
| relay-refund-event | 510 | absent | summary | 3 | 254 | 2/2 | tallyho/workflow.py: no, 7; tallyho/models.py: no, 7 | 355.4 |
| relay-store-count | 510 | absent | summary | 3 | 129 | 3/3 | tallyho/store/base.py: no, 7; tallyho/store/memory.py: no, 7; tallyho/store/jsonfile.py: no, 6 | 218.4 |

Lesson shown in the pack at task start: 0 of 10. In the hook pack: 9 of 10. In the hook pack or a pre-read answer: 9 of 10.

Lesson shown in full (the hook pack at the summary or full tier, or a pre-read answer): 8 of 10. Relevant files named in the hook pack: 14 of 14. Packs marked degraded: 0.

Semantic layer: on. Hook pack latency (5 timed requests per task): median 253.2 ms of the tasks' medians (10 tasks), slowest request 547.3 ms. Waited for embeddings before the hook pack: median 30026 ms, longest 34026 ms.
