# First packs: is the task's own lesson in them?

Noise notes: 500. Tasks: 10. No agent ran.

| task | records seeded | pack at task start | hook pack | records in hook pack | omitted | relevant files named | pre-read (file: lesson, records) | hook pack ms (median) |
|---|---|---|---|---|---|---|---|---|
| relay-coupon-remove | 510 | absent | absent | 0 | 0 | 1/1 | tallyho/pricing/coupons.py: yes, 6 | 16.0 |
| relay-customer-region | 510 | summary | summary | 3 | 166 | 2/2 | tallyho/models.py: no, 6; tallyho/validate.py: no, 7 | 232.4 |
| relay-ledger-refund | 510 | summary | summary | 2 | 204 | 1/1 | tallyho/ledger.py: no, 6 | 288.6 |
| relay-line-taxes | 510 | summary | summary | 3 | 170 | 1/1 | tallyho/pricing/quote.py: no, 6 | 233.3 |
| relay-money-plain | 510 | absent | absent | 0 | 0 | 1/1 | tallyho/money.py: yes, 6 | 15.3 |
| relay-order-ids | 510 | absent | absent | 0 | 0 | 1/1 | tallyho/repository.py: yes, 6 | 15.6 |
| relay-product-slug | 510 | absent | absent | 0 | 0 | 1/1 | tallyho/models.py: yes, 7 | 15.5 |
| relay-quote-split | 510 | summary | summary | 3 | 170 | 1/1 | tallyho/pricing/quote.py: no, 6 | 233.3 |
| relay-refund-event | 510 | absent | absent | 2 | 250 | 2/2 | tallyho/workflow.py: yes, 6; tallyho/models.py: no, 7 | 344.8 |
| relay-store-count | 510 | absent | absent | 3 | 117 | 3/3 | tallyho/store/base.py: yes, 6; tallyho/store/memory.py: no, 7; tallyho/store/jsonfile.py: no, 6 | 192.6 |

Lesson shown in the pack at task start: 4 of 10. In the hook pack: 4 of 10. In the hook pack or a pre-read answer: 10 of 10.

Lesson shown in full (the hook pack at the summary or full tier, or a pre-read answer): 10 of 10. Relevant files named in the hook pack: 14 of 14. Packs marked degraded: 0.

Semantic layer: off. Hook pack latency (5 timed requests per task): median 232.4 ms of the tasks' medians (10 tasks), slowest request 346.8 ms. Waited for embeddings before the hook pack: median 1 ms, longest 1 ms.
