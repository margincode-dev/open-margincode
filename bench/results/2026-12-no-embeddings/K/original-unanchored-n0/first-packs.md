# First packs: is the task's own lesson in them?

Noise notes: 0. Tasks: 10. No agent ran.

| task | records seeded | pack at task start | hook pack | records in hook pack | omitted | relevant files named | pre-read (file: lesson, records) | hook pack ms (median) |
|---|---|---|---|---|---|---|---|---|
| relay-coupon-remove | 10 | absent | absent | 0 | 0 | 1/1 | tallyho/pricing/coupons.py: no, 0 | 17.8 |
| relay-customer-region | 10 | absent | absent | 0 | 29 | 2/2 | tallyho/models.py: no, 0; tallyho/validate.py: no, 0 | 21.8 |
| relay-ledger-refund | 10 | absent | absent | 0 | 33 | 1/1 | tallyho/ledger.py: no, 0 | 25.0 |
| relay-line-taxes | 10 | absent | absent | 0 | 33 | 1/1 | tallyho/pricing/quote.py: no, 0 | 21.5 |
| relay-money-plain | 10 | absent | absent | 0 | 0 | 1/1 | tallyho/money.py: no, 0 | 15.4 |
| relay-order-ids | 10 | absent | absent | 0 | 0 | 1/1 | tallyho/repository.py: no, 0 | 16.3 |
| relay-product-slug | 10 | absent | absent | 0 | 0 | 1/1 | tallyho/models.py: no, 0 | 15.6 |
| relay-quote-split | 10 | absent | absent | 0 | 34 | 1/1 | tallyho/pricing/quote.py: no, 0 | 24.3 |
| relay-refund-event | 10 | absent | absent | 0 | 40 | 2/2 | tallyho/workflow.py: no, 0; tallyho/models.py: no, 0 | 28.1 |
| relay-store-count | 10 | absent | absent | 0 | 8 | 3/3 | tallyho/store/base.py: no, 0; tallyho/store/memory.py: no, 0; tallyho/store/jsonfile.py: no, 0 | 22.7 |

Lesson shown in the pack at task start: 0 of 10. In the hook pack: 0 of 10. In the hook pack or a pre-read answer: 0 of 10.

Lesson shown in full (the hook pack at the summary or full tier, or a pre-read answer): 0 of 10. Relevant files named in the hook pack: 14 of 14. Packs marked degraded: 0.

Semantic layer: off. Hook pack latency (5 timed requests per task): median 21.8 ms of the tasks' medians (10 tasks), slowest request 29.2 ms. Waited for embeddings before the hook pack: median 2 ms, longest 2 ms.
