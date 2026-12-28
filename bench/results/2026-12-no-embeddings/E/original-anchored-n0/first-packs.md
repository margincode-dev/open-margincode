# First packs: is the task's own lesson in them?

Noise notes: 0. Tasks: 10. No agent ran.

| task | records seeded | pack at task start | hook pack | records in hook pack | omitted | relevant files named | pre-read (file: lesson, records) | hook pack ms (median) |
|---|---|---|---|---|---|---|---|---|
| relay-coupon-remove | 10 | absent | summary | 4 | 12 | 1/1 | tallyho/pricing/coupons.py: no, 0 | 54.0 |
| relay-customer-region | 10 | summary | summary | 3 | 48 | 2/2 | tallyho/models.py: no, 1; tallyho/validate.py: no, 0 | 56.4 |
| relay-ledger-refund | 10 | summary | summary | 3 | 49 | 1/1 | tallyho/ledger.py: no, 0 | 52.3 |
| relay-line-taxes | 10 | summary | summary | 3 | 47 | 1/1 | tallyho/pricing/quote.py: no, 0 | 50.9 |
| relay-money-plain | 10 | absent | handle | 4 | 12 | 1/1 | tallyho/money.py: yes, 2 | 44.9 |
| relay-order-ids | 10 | absent | summary | 4 | 11 | 1/1 | tallyho/repository.py: no, 0 | 56.1 |
| relay-product-slug | 10 | absent | summary | 4 | 13 | 1/1 | tallyho/models.py: no, 0 | 47.7 |
| relay-quote-split | 10 | summary | summary | 3 | 48 | 1/1 | tallyho/pricing/quote.py: no, 1 | 53.7 |
| relay-refund-event | 10 | absent | summary | 3 | 54 | 2/2 | tallyho/workflow.py: no, 0; tallyho/models.py: no, 1 | 52.5 |
| relay-store-count | 10 | absent | summary | 3 | 24 | 3/3 | tallyho/store/base.py: no, 0; tallyho/store/memory.py: no, 0; tallyho/store/jsonfile.py: no, 0 | 50.2 |

Lesson shown in the pack at task start: 4 of 10. In the hook pack: 10 of 10. In the hook pack or a pre-read answer: 10 of 10.

Lesson shown in full (the hook pack at the summary or full tier, or a pre-read answer): 10 of 10. Relevant files named in the hook pack: 14 of 14. Packs marked degraded: 0.

Semantic layer: on. Hook pack latency (5 timed requests per task): median 52.5 ms of the tasks' medians (10 tasks), slowest request 161.3 ms. Waited for embeddings before the hook pack: median 8007 ms, longest 30023 ms.
