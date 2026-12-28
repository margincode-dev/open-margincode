# First packs: is the task's own lesson in them?

Noise notes: 0. Tasks: 10. No agent ran.

| task | records seeded | pack at task start | hook pack | records in hook pack | omitted | relevant files named | pre-read (file: lesson, records) | hook pack ms (median) |
|---|---|---|---|---|---|---|---|---|
| relay-coupon-remove | 10 | absent | absent | 3 | 43 | 1/1 | tallyho/pricing/coupons.py: yes, 1 | 28.5 |
| relay-customer-region | 10 | absent | absent | 0 | 0 | 1/2 | tallyho/models.py: no, 1; tallyho/validate.py: yes, 1 | 16.0 |
| relay-ledger-refund | 10 | handle | handle | 2 | 0 | 1/1 | tallyho/ledger.py: yes, 1 | 20.1 |
| relay-line-taxes | 10 | absent | absent | 0 | 0 | 1/1 | tallyho/pricing/quote.py: yes, 1 | 15.8 |
| relay-money-plain | 10 | omitted #5 | omitted #5 | 2 | 42 | 1/1 | tallyho/money.py: yes, 2 | 30.1 |
| relay-order-ids | 10 | full | full | 1 | 11 | 1/1 | tallyho/repository.py: no, 0 | 20.3 |
| relay-product-slug | 10 | absent | absent | 0 | 0 | 1/1 | tallyho/models.py: yes, 1 | 17.1 |
| relay-quote-split | 10 | absent | absent | 3 | 25 | 1/1 | tallyho/pricing/quote.py: no, 0 | 25.3 |
| relay-refund-event | 10 | absent | absent | 2 | 40 | 2/2 | tallyho/workflow.py: yes, 1; tallyho/models.py: no, 1 | 31.1 |
| relay-store-count | 10 | absent | absent | 0 | 0 | 2/3 | tallyho/store/base.py: yes, 1; tallyho/store/memory.py: no, 0; tallyho/store/jsonfile.py: no, 0 | 18.1 |

Lesson shown in the pack at task start: 2 of 10. In the hook pack: 2 of 10. In the hook pack or a pre-read answer: 9 of 10.

Lesson shown in full (the hook pack at the summary or full tier, or a pre-read answer): 9 of 10. Relevant files named in the hook pack: 12 of 14. Packs marked degraded: 0.

Semantic layer: off. Hook pack latency (5 timed requests per task): median 20.3 ms of the tasks' medians (10 tasks), slowest request 33.1 ms. Waited for embeddings before the hook pack: median 3 ms, longest 4 ms.
