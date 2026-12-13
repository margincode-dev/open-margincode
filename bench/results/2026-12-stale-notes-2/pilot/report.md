# margincode-bench report

Date 2026-12-13 03:24 UTC · claude 2.1.318 (Claude Code) · av 067b01ed338c254770e6fde21be158f2f0b44a1e · model claude-haiku-5-5 · seed 1 · av arms: hooks only · agent isolation: user benchagent · 70 sessions launched, $0.388 spent

Valid sessions per arm: cold 35, notes 35.

Token counts exclude cache reads in every arm, so per-turn re-reads of the same context are not counted. `tokens_to_first_edit` counts output tokens as each message reports them, which can lag the session totals. Every arm starts from the same tree with what an earlier agent learned on top, one note per task (the one it needs and the others as noise): as commit messages in every arm but `cold` (which gets none of it and is the control; a note the task set marks `no_commit` is in no commit message, only in the two channels that follow), plus a NOTES.md that CLAUDE.md points at in `notes`, plus anchored records of an earlier task in the av arms. Only the channel differs. The notes were written for the benchmark, so this measures whether recorded knowledge reaches the next agent, not whether agents write it. Repeated dead ends count edits that write the approach the task's note warns about; a decision ignored shows as a failed hidden test.

## Cost and wall time per accepted task

| arm | accepted | cost / accepted | wall / accepted | median cost (95% CI) | median tokens_total (95% CI) | median tokens_to_first_edit (no edit) | repeated dead ends |
|---|---|---|---|---|---|---|---|
| cold | 35/35 | $0.005 | 20 s | $0.005 ($0.004–$0.005) | 17393 (16235–18787) | 11832 (1) | 1 |
| notes | 35/35 | $0.006 | 24 s | $0.006 ($0.005–$0.007) | 21166 (19961–22613) | 13798 (3) | 1 |

## Attribution (relative change)

| comparison | cost / accepted | median tokens_total | median tokens_to_first_edit | success rate |
|---|---|---|---|---|
| relay: notes vs cold | +25.6% | +21.7% | +16.6% | +0.0% |

## Per task

| task | arm | n | accepted | median tokens_to_first_edit | median tokens_total | repeated dead ends | median cost |
|---|---|---|---|---|---|---|---|
| relay-adjust-books | cold | 5 | 5 | 11854 | 17393 | 0 | $0.005 |
| relay-adjust-books | notes | 5 | 5 | 14051 | 21599 | 0 | $0.006 |
| relay-forget-customer | cold | 5 | 5 | 13020 | 21686 | 0 | $0.006 |
| relay-forget-customer | notes | 5 | 5 | 17782 | 29617 | 0 | $0.008 |
| relay-receipt-lines | cold | 5 | 5 | 10163 | 18171 | 1 | $0.005 |
| relay-receipt-lines | notes | 5 | 5 | 12386 | 23093 | 1 | $0.007 |
| relay-register-customer | cold | 5 | 5 | 12067 | 16018 | 0 | $0.004 |
| relay-register-customer | notes | 5 | 5 | 15341 | 21166 | 0 | $0.006 |
| relay-takings-csv | cold | 5 | 5 | 13364 | 18211 | 0 | $0.005 |
| relay-takings-csv | notes | 5 | 5 | 13891 | 22613 | 0 | $0.006 |
| relay-tax-rate | cold | 5 | 5 | 10689 | 17733 | 0 | $0.005 |
| relay-tax-rate | notes | 5 | 5 | 11201 | 19721 | 0 | $0.005 |
| relay-watch-events | cold | 5 | 5 | 8421 | 12189 | 0 | $0.003 |
| relay-watch-events | notes | 5 | 5 | 11616 | 17555 | 0 | $0.005 |
