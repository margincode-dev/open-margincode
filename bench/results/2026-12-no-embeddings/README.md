# Note delivery without embeddings

**Status (2026-12-13): not run yet.** Designed and pre-registered; the 16 runs happen on the
owner's PC after [`PREREG.md`](PREREG.md) is merged. Free: no model, no agent, no money.

The question, what is already measured, what the code does without a semantic layer, the 16
cells and what they cannot show: [`DESIGN.md`](DESIGN.md). The decision rule:
[`PREREG.md`](PREREG.md). The commands: [`RUN.md`](RUN.md).

## What is here

| path | what it is |
|---|---|
| `DESIGN.md` | the question, the earlier results it builds on (with their numbers), the code facts, the cells and metrics, the limits |
| `PREREG.md` | the rule, fixed before any E run: per (goal, lesson, N) cell, K against E on "lesson shown in full" out of 10 |
| `RUN.md` | for the PC operator: build, the two daemons (K without, E with Ollama `embeddinggemma-2` and Qdrant), the 16 `first-packs` runs, `meta.txt`, the analysis |
| `analyze.py` | reads the 16 `first-packs.jsonl`, prints the 8-row table with the registered outcome, the lesson at start and in the hook pack, the files named, the packs marked degraded (an E cell given the full-text fallback is flagged) and the latency, writes `analysis.md` |
| `fixture-made-up/` | **made-up rows, not a result**, one cell per branch of the rule and of the checks; `check.sh` runs `analyze.py` on it and diffs `expected.txt` |

The task sets are [`bench/tasks-relay`](../../tasks-relay/README.md) and its three generated
variants ([`bench/tasks-relay/variants`](../../tasks-relay/variants/README.md)).

## Result

Not run yet. This section is filled from `analysis.md` after the registered run, whichever way
it falls.
