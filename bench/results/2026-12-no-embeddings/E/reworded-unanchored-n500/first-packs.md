# First packs: is the task's own lesson in them?

Noise notes: 500. Tasks: 10. No agent ran.

| task | records seeded | pack at task start | hook pack | records in hook pack | omitted | relevant files named | pre-read (file: lesson, records) | hook pack ms (median) |
|---|---|---|---|---|---|---|---|---|
| relay-coupon-remove | 510 | absent | absent | 3 | 221 | 1/1 | tallyho/pricing/coupons.py: no, 6 | 311.6 |
| relay-customer-region | 510 | absent | absent | 4 | 37 | 2/2 | tallyho/models.py: no, 7; tallyho/validate.py: no, 7 | 106.2 |
| relay-ledger-refund | 510 | absent | absent | 3 | 55 | 1/1 | tallyho/ledger.py: no, 6 | 119.7 |
| relay-line-taxes | 510 | absent | summary | 3 | 39 | 1/1 | tallyho/pricing/quote.py: no, 6 | 101.8 |
| relay-money-plain | 510 | absent | absent | 3 | 179 | 1/1 | tallyho/money.py: no, 7 | 254.5 |
| relay-order-ids | 510 | absent | absent | 4 | 95 | 1/1 | tallyho/repository.py: no, 7 | 174.3 |
| relay-product-slug | 510 | absent | absent | 4 | 37 | 1/1 | tallyho/models.py: no, 7 | 97.9 |
| relay-quote-split | 510 | absent | absent | 3 | 129 | 1/1 | tallyho/pricing/quote.py: no, 7 | 200.1 |
| relay-refund-event | 510 | absent | absent | 3 | 188 | 2/2 | tallyho/workflow.py: no, 7; tallyho/models.py: no, 7 | 276.2 |
| relay-store-count | 510 | absent | handle | 4 | 35 | 3/3 | tallyho/store/base.py: no, 6; tallyho/store/memory.py: no, 7; tallyho/store/jsonfile.py: no, 6 | 101.5 |

Lesson shown in the pack at task start: 0 of 10. In the hook pack: 2 of 10. In the hook pack or a pre-read answer: 2 of 10.

Lesson shown in full (the hook pack at the summary or full tier, or a pre-read answer): 1 of 10. Relevant files named in the hook pack: 14 of 14. Packs marked degraded: 0.

Semantic layer: on. Hook pack latency (5 timed requests per task): median 174.3 ms of the tasks' medians (10 tasks), slowest request 373.1 ms. Waited for embeddings before the hook pack: median 30023 ms, longest 32028 ms.
