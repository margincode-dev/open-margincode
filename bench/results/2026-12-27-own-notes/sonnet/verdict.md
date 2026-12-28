# Claude Sonnet 5.5, 5 rounds

**Not shown.** `av` against `cold`: +16 points. Of the 50 pairs, 11 were solved with `av` only and 3 without it only (exact sign test, two-sided p 0.0574); 4 tasks went up, 1 down.
The stricter view, with the ten tasks as the units: p 0.375.
`av` against `NOTES.md`: a plain notes file did better (-20 points, p 0.002).

| task | cold | notes | av | the notes hold the lesson |
|---|---|---|---|---|
| relay-coupon-remove | 5/5 | 5/5 | 5/5 | 4/5 |
| relay-customer-region | 0/5 | 0/5 | 0/5 | 4/5 |
| relay-ledger-refund | 2/5 | 5/5 | 5/5 | 5/5 |
| relay-line-taxes | 4/5 | 5/5 | 1/5 | 5/5 |
| relay-money-plain | 5/5 | 5/5 | 5/5 | 5/5 |
| relay-order-ids | 0/5 | 4/5 | 2/5 | 5/5 |
| relay-product-slug | 0/5 | 5/5 | 1/5 | 5/5 |
| relay-quote-split | 5/5 | 5/5 | 5/5 | 5/5 |
| relay-refund-event | 0/5 | 5/5 | 5/5 | 5/5 |
| relay-store-count | 5/5 | 5/5 | 5/5 | 5/5 |
| **all** | 26/50 | 44/50 | 34/50 | 48/50 |

| arm | mean cost | cost per solved task | with the writers' cost | input tokens | turns | seconds |
|---|---|---|---|---|---|---|
| cold | $0.0485 | $0.0933 | $0.0933 | 114,870 | 7.3 | 13 |
| notes | $0.0676 | $0.0768 | $0.1607 | 143,620 | 8.9 | 17 |
| av | $0.0558 | $0.0821 | $0.1906 | 111,013 | 7.4 | 17 |

Writers: 50, $3.69; 24 failed the first review, 24 of those passed in the end; 114 notes, 0 left none, 0 gave no list.
Broken sessions (run once more; broken twice is not solved): none.
Commands that look like a fetch: 0.
