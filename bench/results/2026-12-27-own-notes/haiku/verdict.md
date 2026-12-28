# Claude Haiku 5.5, 5 rounds

**Not shown.** `av` against `cold`: +10 points. Of the 50 pairs, 7 were solved with `av` only and 2 without it only (exact sign test, two-sided p 0.1797); 3 tasks went up, 0 down.
The stricter view, with the ten tasks as the units: p 0.250.
`av` against `NOTES.md`: no difference shown between Margincode and a plain notes file (-8 points, p 0.344).

| task | cold | notes | av | the notes hold the lesson |
|---|---|---|---|---|
| relay-coupon-remove | 5/5 | 5/5 | 5/5 | 4/5 |
| relay-customer-region | 0/5 | 0/5 | 1/5 | 4/5 |
| relay-ledger-refund | 2/5 | 3/5 | 2/5 | 5/5 |
| relay-line-taxes | 5/5 | 5/5 | 5/5 | 5/5 |
| relay-money-plain | 5/5 | 5/5 | 5/5 | 4/5 |
| relay-order-ids | 0/5 | 2/5 | 1/5 | 5/5 |
| relay-product-slug | 0/5 | 1/5 | 0/5 | 5/5 |
| relay-quote-split | 5/5 | 5/5 | 5/5 | 5/5 |
| relay-refund-event | 0/5 | 5/5 | 3/5 | 5/5 |
| relay-store-count | 5/5 | 5/5 | 5/5 | 5/5 |
| **all** | 27/50 | 36/50 | 32/50 | 47/50 |

| arm | mean cost | cost per solved task | with the writers' cost | input tokens | turns | seconds |
|---|---|---|---|---|---|---|
| cold | $0.0047 | $0.0087 | $0.0087 | 150,151 | 9.2 | 16 |
| notes | $0.0063 | $0.0087 | $0.0190 | 203,893 | 9.4 | 25 |
| av | $0.0057 | $0.0089 | $0.0205 | 181,300 | 9.7 | 20 |

Writers: 50, $0.37; 27 failed the first review, 27 of those passed in the end; 118 notes, 0 left none, 0 gave no list.
Broken sessions (run once more; broken twice is not solved): none.
Commands that look like a fetch: 0.
