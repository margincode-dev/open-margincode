# First packs: is the task's own lesson in them?

Noise notes: 0. Tasks: 10. No agent ran.

| task | records seeded | pack at task start | hook pack | records in hook pack | omitted | relevant files named | pre-read (file: lesson, records) | hook pack ms (median) |
|---|---|---|---|---|---|---|---|---|
| relay-coupon-remove | 10 | absent | absent | 0 | 0 | 1/1 | tallyho/pricing/coupons.py: yes, 1 | 19.5 |
| relay-customer-region | 10 | summary | summary | 3 | 37 | 2/2 | tallyho/models.py: no, 1; tallyho/validate.py: no, 0 | 34.4 |
| relay-ledger-refund | 10 | summary | summary | 3 | 41 | 1/1 | tallyho/ledger.py: no, 0 | 33.9 |
| relay-line-taxes | 10 | summary | summary | 2 | 38 | 1/1 | tallyho/pricing/quote.py: no, 0 | 28.5 |
| relay-money-plain | 10 | absent | absent | 0 | 0 | 1/1 | tallyho/money.py: yes, 2 | 15.3 |
| relay-order-ids | 10 | absent | absent | 0 | 0 | 1/1 | tallyho/repository.py: yes, 1 | 16.4 |
| relay-product-slug | 10 | absent | absent | 0 | 0 | 1/1 | tallyho/models.py: yes, 1 | 16.2 |
| relay-quote-split | 10 | summary | summary | 2 | 40 | 1/1 | tallyho/pricing/quote.py: no, 1 | 31.8 |
| relay-refund-event | 10 | absent | absent | 2 | 47 | 2/2 | tallyho/workflow.py: yes, 1; tallyho/models.py: no, 1 | 35.5 |
| relay-store-count | 10 | absent | absent | 1 | 13 | 3/3 | tallyho/store/base.py: yes, 1; tallyho/store/memory.py: no, 0; tallyho/store/jsonfile.py: no, 0 | 24.0 |

Lesson shown in the pack at task start: 4 of 10. In the hook pack: 4 of 10. In the hook pack or a pre-read answer: 10 of 10.

Lesson shown in full (the hook pack at the summary or full tier, or a pre-read answer): 10 of 10. Relevant files named in the hook pack: 14 of 14. Packs marked degraded: 0.

Semantic layer: off. Hook pack latency (5 timed requests per task): median 28.5 ms of the tasks' medians (10 tasks), slowest request 40.7 ms. Waited for embeddings before the hook pack: median 1 ms, longest 1 ms.
