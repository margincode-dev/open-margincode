# First packs: is the task's own lesson in them?

Noise notes: 0. Tasks: 10. No agent ran.

| task | records seeded | pack at task start | hook pack | records in hook pack | omitted | relevant files named | pre-read (file: lesson, records) | hook pack ms (median) |
|---|---|---|---|---|---|---|---|---|
| relay-coupon-remove | 10 | absent | absent | 0 | 35 | 1/1 | tallyho/pricing/coupons.py: no, 0 | 21.3 |
| relay-customer-region | 10 | absent | absent | 0 | 0 | 1/2 | tallyho/models.py: no, 0; tallyho/validate.py: no, 0 | 14.8 |
| relay-ledger-refund | 10 | absent | absent | 0 | 0 | 1/1 | tallyho/ledger.py: no, 0 | 16.1 |
| relay-line-taxes | 10 | absent | absent | 0 | 0 | 1/1 | tallyho/pricing/quote.py: no, 0 | 16.2 |
| relay-money-plain | 10 | absent | absent | 0 | 35 | 1/1 | tallyho/money.py: no, 0 | 22.2 |
| relay-order-ids | 10 | absent | absent | 0 | 0 | 1/1 | tallyho/repository.py: no, 0 | 21.7 |
| relay-product-slug | 10 | absent | absent | 0 | 0 | 1/1 | tallyho/models.py: no, 0 | 15.0 |
| relay-quote-split | 10 | absent | absent | 0 | 19 | 1/1 | tallyho/pricing/quote.py: no, 0 | 20.6 |
| relay-refund-event | 10 | absent | absent | 0 | 33 | 2/2 | tallyho/workflow.py: no, 0; tallyho/models.py: no, 0 | 21.4 |
| relay-store-count | 10 | absent | absent | 0 | 0 | 2/3 | tallyho/store/base.py: no, 0; tallyho/store/memory.py: no, 0; tallyho/store/jsonfile.py: no, 0 | 15.9 |

Lesson shown in the pack at task start: 0 of 10. In the hook pack: 0 of 10. In the hook pack or a pre-read answer: 0 of 10.

Lesson shown in full (the hook pack at the summary or full tier, or a pre-read answer): 0 of 10. Relevant files named in the hook pack: 12 of 14. Packs marked degraded: 0.

Semantic layer: off. Hook pack latency (5 timed requests per task): median 20.6 ms of the tasks' medians (10 tasks), slowest request 34.5 ms. Waited for embeddings before the hook pack: median 4 ms, longest 4 ms.
