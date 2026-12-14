# First packs: is the task's own lesson in them?

Noise notes: 0. Tasks: 10. No agent ran.

| task | records seeded | pack at task start | hook pack | records in hook pack | omitted | relevant files named | pre-read (file: lesson, records) | hook pack ms (median) |
|---|---|---|---|---|---|---|---|---|
| relay-coupon-remove | 10 | absent | handle | 3 | 56 | 1/1 | tallyho/pricing/coupons.py: no, 0 | 47.3 |
| relay-customer-region | 10 | absent | omitted #3 | 4 | 16 | 2/2 | tallyho/models.py: no, 0; tallyho/validate.py: no, 0 | 47.5 |
| relay-ledger-refund | 10 | absent | omitted #4 | 3 | 12 | 1/1 | tallyho/ledger.py: no, 0 | 44.2 |
| relay-line-taxes | 10 | absent | handle | 4 | 17 | 1/1 | tallyho/pricing/quote.py: no, 0 | 46.7 |
| relay-money-plain | 10 | absent | omitted #4 | 3 | 53 | 1/1 | tallyho/money.py: no, 0 | 37.9 |
| relay-order-ids | 10 | absent | summary | 4 | 22 | 1/1 | tallyho/repository.py: no, 0 | 44.8 |
| relay-product-slug | 10 | absent | omitted #3 | 4 | 16 | 1/1 | tallyho/models.py: no, 0 | 36.3 |
| relay-quote-split | 10 | absent | omitted #5 | 3 | 36 | 1/1 | tallyho/pricing/quote.py: no, 0 | 37.0 |
| relay-refund-event | 10 | absent | absent | 3 | 48 | 2/2 | tallyho/workflow.py: no, 0; tallyho/models.py: no, 0 | 43.4 |
| relay-store-count | 10 | absent | handle | 4 | 14 | 3/3 | tallyho/store/base.py: no, 0; tallyho/store/memory.py: no, 0; tallyho/store/jsonfile.py: no, 0 | 46.0 |

Lesson shown in the pack at task start: 0 of 10. In the hook pack: 4 of 10. In the hook pack or a pre-read answer: 4 of 10.

Lesson shown in full (the hook pack at the summary or full tier, or a pre-read answer): 1 of 10. Relevant files named in the hook pack: 14 of 14. Packs marked degraded: 0.

Semantic layer: on. Hook pack latency (5 timed requests per task): median 44.8 ms of the tasks' medians (10 tasks), slowest request 66.7 ms. Waited for embeddings before the hook pack: median 8007 ms, longest 10008 ms.
