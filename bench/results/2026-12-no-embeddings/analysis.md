# No embeddings: does the task's own lesson reach its pack? (K = no semantic layer, E = embeddinggemma-2)

From `/home/op/projects/open-margincode/bench/results/2026-12-no-embeddings`. Shown in full = the hook pack at the summary or full tier, or a pre-read answer; out of 10 tasks.
Outcome by PREREG.md: E at least 2 more than K = embeddings matter for notes; within 1 = no difference; K at least 2 more = K better by 2+.
Start / hook = tasks whose task-start pack and hook pack show the lesson at any tier (a handle included). Files named = the task's relevant files the hook pack names.
Degraded start / hook = tasks whose task-start pack and hook pack are marked degraded, for every run that wrote rows. A degraded E pack got the full-text fallback over the records that K never gets (`apply_semantic`, crates/margincode-pack/src/assemble.rs): an E run whose hook pack is degraded `semantic` in any task is flagged. A flag changes no outcome.

| goal | lesson | noise | K in full | E in full | E - K | outcome | K start / hook | E start / hook | K files named | E files named | K degraded start / hook | E degraded start / hook | flag | K pack ms (median) | E pack ms (median) | E embedding wait ms (median) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| original | anchored | 0 | 10 | 10 | +0 | no difference | 4 / 4 | 4 / 10 | 14/14 | 14/14 | 0 / 0 | 5 / 0 | - | 28.5 | 52.5 | 8007.0 |
| original | anchored | 500 | 10 | 10 | +0 | no difference | 4 / 4 | 4 / 9 | 14/14 | 14/14 | 0 / 0 | 4 / 0 | - | 232.4 | 270.2 | 30024.0 |
| original | unanchored | 0 | 0 | 10 | +10 | embeddings matter for notes | 0 / 0 | 0 / 10 | 14/14 | 14/14 | 0 / 0 | 1 / 0 | - | 21.8 | 37.4 | 8007.0 |
| original | unanchored | 500 | 0 | 8 | +8 | embeddings matter for notes | 0 / 0 | 0 / 9 | 14/14 | 14/14 | 0 / 0 | 4 / 0 | - | 225.8 | 253.2 | 30026.0 |
| reworded | anchored | 0 | 9 | 9 | +0 | no difference | 2 / 2 | 2 / 3 | 12/14 | 14/14 | 0 / 0 | 3 / 0 | - | 20.3 | 58.9 | 10008.0 |
| reworded | anchored | 500 | 0 | 3 | +3 | embeddings matter for notes | 0 / 0 | 0 / 2 | 12/14 | 14/14 | 0 / 0 | 4 / 0 | - | 141.2 | 176.6 | 30026.0 |
| reworded | unanchored | 0 | 0 | 1 | +1 | no difference | 0 / 0 | 0 / 4 | 12/14 | 14/14 | 0 / 0 | 1 / 0 | - | 20.6 | 44.8 | 8007.0 |
| reworded | unanchored | 500 | 0 | 1 | +1 | no difference | 0 / 0 | 0 / 2 | 12/14 | 14/14 | 0 / 0 | 0 / 0 | - | 138.3 | 174.3 | 30023.0 |

Cells by outcome: embeddings matter for notes: 3; no difference: 5.
Cells flagged (an E hook pack degraded `semantic`, so given the full-text fallback): 0.
Daemon K: hook pack latency, median of the 8 cells' medians 138.3 ms, slowest request 353.6 ms. No pass or fail (PREREG.md).
Daemon E: hook pack latency, median of the 8 cells' medians 174.3 ms, slowest request 547.3 ms. No pass or fail (PREREG.md).
