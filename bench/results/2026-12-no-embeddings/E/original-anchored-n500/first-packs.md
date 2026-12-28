# First packs: is the task's own lesson in them?

Noise notes: 500. Tasks: 10. No agent ran.

| task | records seeded | pack at task start | hook pack | records in hook pack | omitted | relevant files named | pre-read (file: lesson, records) | hook pack ms (median) |
|---|---|---|---|---|---|---|---|---|
| relay-coupon-remove | 510 | absent | summary | 4 | 33 | 1/1 | tallyho/pricing/coupons.py: no, 6 | 104.8 |
| relay-customer-region | 510 | summary | summary | 3 | 190 | 2/2 | tallyho/models.py: no, 6; tallyho/validate.py: no, 8 | 274.4 |
| relay-ledger-refund | 510 | summary | summary | 3 | 216 | 1/1 | tallyho/ledger.py: no, 6 | 307.9 |
| relay-line-taxes | 510 | summary | summary | 2 | 179 | 1/1 | tallyho/pricing/quote.py: no, 6 | 270.2 |
| relay-money-plain | 510 | absent | summary | 4 | 34 | 1/1 | tallyho/money.py: no, 7 | 95.6 |
| relay-order-ids | 510 | absent | absent | 4 | 32 | 1/1 | tallyho/repository.py: yes, 6 | 105.3 |
| relay-product-slug | 510 | absent | summary | 4 | 33 | 1/1 | tallyho/models.py: no, 7 | 101.7 |
| relay-quote-split | 510 | summary | summary | 3 | 186 | 1/1 | tallyho/pricing/quote.py: no, 6 | 278.1 |
| relay-refund-event | 510 | absent | summary | 3 | 258 | 2/2 | tallyho/workflow.py: no, 7; tallyho/models.py: no, 7 | 367.1 |
| relay-store-count | 510 | absent | summary | 3 | 130 | 3/3 | tallyho/store/base.py: no, 6; tallyho/store/memory.py: no, 7; tallyho/store/jsonfile.py: no, 6 | 229.1 |

Lesson shown in the pack at task start: 4 of 10. In the hook pack: 9 of 10. In the hook pack or a pre-read answer: 10 of 10.

Lesson shown in full (the hook pack at the summary or full tier, or a pre-read answer): 10 of 10. Relevant files named in the hook pack: 14 of 14. Packs marked degraded: 0.

Semantic layer: on. Hook pack latency (5 timed requests per task): median 270.2 ms of the tasks' medians (10 tasks), slowest request 416.6 ms. Waited for embeddings before the hook pack: median 30024 ms, longest 32024 ms.
