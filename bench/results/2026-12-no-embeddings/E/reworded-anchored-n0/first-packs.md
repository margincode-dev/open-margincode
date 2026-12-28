# First packs: is the task's own lesson in them?

Noise notes: 0. Tasks: 10. No agent ran.

| task | records seeded | pack at task start | hook pack | records in hook pack | omitted | relevant files named | pre-read (file: lesson, records) | hook pack ms (median) |
|---|---|---|---|---|---|---|---|---|
| relay-coupon-remove | 10 | absent | omitted #7 | 3 | 57 | 1/1 | tallyho/pricing/coupons.py: yes, 1 | 60.2 |
| relay-customer-region | 10 | absent | omitted #3 | 4 | 16 | 2/2 | tallyho/models.py: no, 1; tallyho/validate.py: yes, 1 | 65.2 |
| relay-ledger-refund | 10 | handle | omitted #4 | 3 | 12 | 1/1 | tallyho/ledger.py: yes, 1 | 46.1 |
| relay-line-taxes | 10 | absent | handle | 4 | 17 | 1/1 | tallyho/pricing/quote.py: yes, 1 | 62.7 |
| relay-money-plain | 10 | omitted #5 | omitted #6 | 3 | 53 | 1/1 | tallyho/money.py: yes, 2 | 49.1 |
| relay-order-ids | 10 | full | handle | 3 | 23 | 1/1 | tallyho/repository.py: yes, 1 | 54.6 |
| relay-product-slug | 10 | absent | omitted #3 | 4 | 17 | 1/1 | tallyho/models.py: yes, 1 | 61.3 |
| relay-quote-split | 10 | absent | omitted #6 | 3 | 36 | 1/1 | tallyho/pricing/quote.py: no, 0 | 50.3 |
| relay-refund-event | 10 | absent | absent | 3 | 49 | 2/2 | tallyho/workflow.py: yes, 1; tallyho/models.py: no, 1 | 52.8 |
| relay-store-count | 10 | absent | handle | 4 | 14 | 3/3 | tallyho/store/base.py: yes, 1; tallyho/store/memory.py: no, 0; tallyho/store/jsonfile.py: no, 0 | 58.9 |

Lesson shown in the pack at task start: 2 of 10. In the hook pack: 3 of 10. In the hook pack or a pre-read answer: 9 of 10.

Lesson shown in full (the hook pack at the summary or full tier, or a pre-read answer): 9 of 10. Relevant files named in the hook pack: 14 of 14. Packs marked degraded: 0.

Semantic layer: on. Hook pack latency (5 timed requests per task): median 58.9 ms of the tasks' medians (10 tasks), slowest request 122.7 ms. Waited for embeddings before the hook pack: median 10008 ms, longest 10019 ms.
