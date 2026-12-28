# claudehaiku55, 8 rounds

The first test ended "Not shown" on both models. The line above the notes was changed after reading its
transcripts, and these are ten new tasks. The old line was not compared with the new one on them, so nothing here
says how much of a difference is due to the wording. Haiku's verdict is the headline; Sonnet's stands beside it.

**Helps.** `av` against `cold`: +21 points. Of the 80 pairs, 17 were solved with `av` only and 0 without it only (exact sign test, two-sided p 0.0000); 7 tasks went up, 0 down.
The stricter view, with the ten tasks as the units: p 0.016.
`av` against `NOTES.md`: a plain notes file did better (-18 points, p 0.009).

| task | cold | notes | av | the notes hold the lesson |
|---|---|---|---|---|
| relay-cli-customer | 0/8 | 7/8 | 1/8 | 8/8 |
| relay-coupon-validity | 0/8 | 1/8 | 1/8 | 8/8 |
| relay-export-coupons | 0/8 | 1/8 | 0/8 | 8/8 |
| relay-find-customers | 0/8 | 0/8 | 0/8 | 8/8 |
| relay-order-limit | 8/8 | 8/8 | 8/8 | 7/8 |
| relay-receipt-footer | 0/8 | 7/8 | 6/8 | 8/8 |
| relay-remove-customer | 0/8 | 6/8 | 4/8 | 8/8 |
| relay-sold-total | 1/8 | 7/8 | 2/8 | 8/8 |
| relay-store-credit | 0/8 | 0/8 | 1/8 | 8/8 |
| relay-web-config | 0/8 | 3/8 | 3/8 | 8/8 |
| **all** | 9/80 | 40/80 | 26/80 | 79/80 |

| arm | mean cost | cost per solved task | with the writers' cost | input tokens | turns | seconds |
|---|---|---|---|---|---|---|
| cold | $0.0048 | $0.0424 | $0.0424 | 153,310 | 8.8 | 15 |
| notes | $0.0061 | $0.0121 | $0.0287 | 208,732 | 8.9 | 23 |
| av | $0.0057 | $0.0176 | $0.0432 | 195,845 | 9.7 | 20 |

Writers: 80, $0.67; 49 failed the first review, 49 of those passed in the end; 190 notes, 0 left none, 0 gave no list.
Broken sessions (run once more; broken twice is not solved): none.
Commands that look like a fetch: 0.
