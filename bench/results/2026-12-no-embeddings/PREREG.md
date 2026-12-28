# Pre-registration: note delivery with and without embeddings

Written 2026-12-13, before any run on the E daemon (an embedder and Qdrant). The design, the
cells and the metrics are in [`DESIGN.md`](DESIGN.md); the commands in [`RUN.md`](RUN.md); the
analysis is [`analyze.py`](analyze.py), checked on made-up data by
[`fixture-made-up/check.sh`](fixture-made-up/check.sh). This file is fixed once it is merged; a
change after that is an amendment, dated, with its reason, and made before the E runs.

The K side was run once in a development container before this file was written, as a smoke
test of the commands (debug build, no results kept here). Its numbers were seen. That is why the
rule below compares K and E on the registered PC run only, and the smoke numbers are not used.

## Runs

The 16 `margincode-bench first-packs` runs of DESIGN.md, on one machine, from one build, as
RUN.md says: goal {original, reworded} × lesson {anchored, unanchored} × noise N {0, 500}
(noise seed 1) × daemon {K, E}. One run per cell. All 16 are run and reported; none is rerun to
replace a result. A run that fails (an error, not a result) is rerun once from a fresh daemon
state and the failure is reported beside it.

## Decision rule

For each of the 8 (goal, lesson, N) cells, compare K and E on **"lesson shown in full"** (the
hook pack at the `summary` or `full` tier, or a pre-read answer), out of 10 tasks:

- **"Embeddings matter for notes"** in that cell: E shows the lesson in full in at least 2 more
  tasks than K.
- **"No difference"**: E and K are within 1 task of each other.
- **K better by 2 or more** is reported as such.

The outcome is stated per cell; there is no pooled verdict over the cells. `analyze.py` prints
this outcome for each cell. A cell whose rows say K had a semantic layer, or E had none, or that
does not hold the same ten tasks as the other cells, gets no outcome and is reported as invalid.

Also reported, without a rule: lesson shown at task start and in the hook pack, relevant files
named in the hook pack, and packs marked degraded.

## Latency

Hook pack latency (median of each task's five timed requests, then the median over the ten tasks,
and the slowest request) and the embedding wait are reported for each run. No pass or fail.

## What is reported

Results are reported whichever way they fall, in this directory's README, with the 16 runs'
`first-packs.jsonl`, `first-packs.md` and `analysis.md`, and a line in
`docs/trusted-memory-benchmark.md`.

## What this cell is not

A paid agent run is **not** part of this cell. One would be registered separately, only for a
cell where delivery differs ("embeddings matter for notes" or "K better by 2 or more"), only
after the owner's go-ahead, and with goals that name the API the hidden tests call (see
[`bench/tasks-relay/variants/README.md`](../../tasks-relay/variants/README.md)).
