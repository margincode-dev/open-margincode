# claudesonnet55, 5 rounds

The first test ended "Not shown" on both models. The line above the notes was changed after reading its
transcripts, and these are ten new tasks. The old line was not compared with the new one on them, so nothing here
says how much of a difference is due to the wording. Haiku's verdict is the headline; Sonnet's stands beside it.

**Helps.** `av` against `cold`: +52 points. Of the 50 pairs, 26 were solved with `av` only and 0 without it only (exact sign test, two-sided p 0.0000); 8 tasks went up, 0 down.
The stricter view, with the ten tasks as the units: p 0.008.
`av` against `NOTES.md`: a plain notes file did better (-18 points, p 0.035).

| task | cold | notes | av | the notes hold the lesson |
|---|---|---|---|---|
| relay-cli-customer | 0/5 | 4/5 | 0/5 | 5/5 |
| relay-coupon-validity | 0/5 | 5/5 | 3/5 | 5/5 |
| relay-export-coupons | 0/5 | 3/5 | 5/5 | 5/5 |
| relay-find-customers | 0/5 | 2/5 | 1/5 | 5/5 |
| relay-order-limit | 5/5 | 5/5 | 5/5 | 5/5 |
| relay-receipt-footer | 0/5 | 5/5 | 5/5 | 5/5 |
| relay-remove-customer | 0/5 | 5/5 | 5/5 | 5/5 |
| relay-sold-total | 0/5 | 4/5 | 5/5 | 5/5 |
| relay-store-credit | 0/5 | 3/5 | 1/5 | 5/5 |
| relay-web-config | 0/5 | 4/5 | 1/5 | 5/5 |
| **all** | 5/50 | 40/50 | 31/50 | 50/50 |

| arm | mean cost | cost per solved task | with the writers' cost | input tokens | turns | seconds |
|---|---|---|---|---|---|---|
| cold | $0.0455 | $0.4549 | $0.4549 | 106,734 | 6.8 | 11 |
| notes | $0.0679 | $0.0849 | $0.1859 | 147,836 | 8.8 | 16 |
| av | $0.0577 | $0.0931 | $0.2234 | 120,689 | 7.6 | 15 |

Writers: 50, $4.04; 30 failed the first review, 30 of those passed in the end; 116 notes, 0 left none, 0 gave no list.
Broken sessions (run once more; broken twice is not solved): none.
Commands that look like a fetch: 0.
