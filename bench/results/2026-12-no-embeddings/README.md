# Note delivery without embeddings

**Status: run on 2026-12-13.** All 16 registered runs, on one PC, from one build (`d30cec5`, the
merge that brought [`PREREG.md`](PREREG.md) to `main`). Free: no model, no agent, no money. The
result is [below](#result); the deviations from the plan are [at the end](#deviations-2026-12-14).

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
| `K/`, `E/` | the registered runs: per cell `<goal>-<lesson>-n<N>/` with `first-packs.jsonl` (one row per task), `first-packs.md` and `packs/` (the start pack, hook pack, pre-read answer and receipts of each task), and `<cell>.log`, what the run printed |
| `analysis.md` | what `analyze.py` printed on those rows |
| `meta.txt`, `daemon-k-start.log`, `daemon-e-start.log` | the machine, the build and the stack; the two daemons' start-up lines (K: `semantic layer off`; E: Ollama `embeddinggemma-2`, `semantic layer on`) |

The task sets are [`bench/tasks-relay`](../../tasks-relay/README.md) and its three generated
variants ([`bench/tasks-relay/variants`](../../tasks-relay/variants/README.md)).

## Result

K is the daemon with no semantic layer, E the one with Ollama `embeddinggemma-2` and Qdrant.
"In full" is the registered measure: tasks, of 10, whose own lesson was in the hook pack at the
`summary` or `full` tier or in a pre-read answer. The outcome column is `analysis.md`'s, by
PREREG.md's rule (E at least 2 more than K: "embeddings matter for notes"; within 1: "no
difference").

| goal | lesson | noise notes | K in full | E in full | E - K | registered outcome |
|---|---|---|---|---|---|---|
| original | anchored | 0 | 10 | 10 | +0 | no difference |
| original | anchored | 500 | 10 | 10 | +0 | no difference |
| original | unanchored | 0 | 0 | 10 | +10 | embeddings matter for notes |
| original | unanchored | 500 | 0 | 8 | +8 | embeddings matter for notes |
| reworded | anchored | 0 | 9 | 9 | +0 | no difference |
| reworded | anchored | 500 | 0 | 3 | +3 | embeddings matter for notes |
| reworded | unanchored | 0 | 0 | 1 | +1 | no difference |
| reworded | unanchored | 500 | 0 | 1 | +1 | no difference |

**3 cells "embeddings matter for notes", 5 "no difference"**, none "K better by 2+", none
invalid (every K row says the semantic layer was off, every E row on, and all 16 runs hold the
same ten tasks). No E hook pack was degraded, so no cell is flagged. PREREG.md has no pooled
verdict, and there is none here.

Every number on this page was recounted from the 160 rows of the 16 `first-packs.jsonl`, apart
from `analyze.py`. `python3 analyze.py <this directory>` on the committed rows prints
`analysis.md` again, except its third line, which names the absolute directory it was run in
(`analysis.md` holds the operator's).

### Latency (reported, no pass or fail)

The hook pack request, timed 5 times per task; the median of each task's five, then of the ten
tasks:

| goal | lesson | K, N = 0 | E, N = 0 | K, N = 500 | E, N = 500 |
|---|---|---|---|---|---|
| original | anchored | 28.5 ms | 52.5 ms | 232.4 ms | 270.2 ms |
| original | unanchored | 21.8 ms | 37.4 ms | 225.8 ms | 253.2 ms |
| reworded | anchored | 20.3 ms | 58.9 ms | 141.2 ms | 176.6 ms |
| reworded | unanchored | 20.6 ms | 44.8 ms | 138.3 ms | 174.3 ms |

Over the 8 cells, the median of the cells' medians is 138.3 ms on K and 174.3 ms on E; the
slowest single request was 353.6 ms on K and 547.3 ms on E. The 500 noise notes cost far more
than the embeddings do.

**Embedding wait** (`index_wait_ms`: how long the harness waited, after the task was set up, for
the repo's outbox to drain before asking for the hook pack). On E the cell medians are about 8 to
10 s at N = 0 (8,007 to 10,008 ms) and about 30 s at N = 500 (30,023 to 30,026 ms; single tasks
26,020 to 44,033 ms). On K it is a single check, 0 to 6 ms. The 30 s is a measured drain time,
not a timeout: the wait (`wait_for_index`, `crates/margincode-bench/src/runner.rs`) asks the
daemon's outbox route every 2 s and returns as soon as nothing is pending; its limit is
`--index-wait-secs`, 1800 s by default, which RUN.md does not change, and on reaching it the run
stops with an error instead of writing a row. So every value is the drain time rounded up to the
next 2 s poll, and none came near the limit. One N = 0 task waited 30,023 ms: the first task of
the first E run (original, anchored, `relay-coupon-remove`).

### Setup (from `meta.txt`)

Build `d30cec5`; AMD Ryzen 7 9700X (16 threads), 11 GiB of memory, Linux 6.6.87.2 (WSL2) on a
Windows 11 host. Everything ran in Docker Desktop containers sharing one network namespace: the
daemons and the bench in `rust:1.97.1`, `postgres:16` (one per daemon), `qdrant/qdrant:v1.13.6`
(E only) and `ollama/ollama:0.40.14` with `embeddinggemma-2:latest` (digest `f4981a15b998`,
1.3 GB). **Ollama ran on a GPU** (NVIDIA GeForce RTX 4070 SUPER). The Cloud's launch host has no
GPU, so E's latency, its embedding wait and how often its semantic search misses its timeout here
are not the host's. All 16 runs passed the first time; none was rerun.

## What the registered result says

- **A note anchored to the task's code, with a goal that shares words with it, reaches the agent
  as well without embeddings as with them**: 10 of 10 on both daemons, with no noise and with 500
  noise notes.
- **A note with no anchor never reaches the pack without embeddings**: 0 of 10 at N = 0 and 0 of
  10 at N = 500. With embeddings it does: 10 of 10 and 8 of 10.
- **A reworded goal (no search word shared with the note) and 500 noise notes lose the note on
  both daemons**: 0 of 10 without embeddings, 3 of 10 with. By the rule this cell is "embeddings
  matter for notes" (+3), and it is; the note is still missing in 7 of 10 tasks with them. With no
  noise the same anchored note is shown in full in 9 of 10 tasks on both.
- **Reworded and unanchored**: 0 of 10 without embeddings, 1 of 10 with, at both noise levels,
  registered "no difference". This embedder does not rescue a note that shares no word with the
  goal and has no anchor.

## Read after the run (not registered claims)

What follows is read from the rows and the code after the run. PREREG.md reports these measures
without a rule; nothing here changes an outcome above.

**E's start pack was often marked degraded; its hook pack never was.** Tasks of 10 whose
task-start pack says `degraded`, on E (K: 0 in every cell, start and hook):

| goal | lesson | N = 0 | N = 500 |
|---|---|---|---|
| original | anchored | 5 | 4 |
| original | unanchored | 1 | 4 |
| reworded | anchored | 3 | 4 |
| reworded | unanchored | 1 | 0 |

The value is `["semantic"]` in every one of these 22 rows, and E's hook pack is degraded in 0 of
80. `degraded: ["semantic"]` is set by `apply_semantic` (`crates/margincode-pack/src/assemble.rs`)
when the pack's semantic search returned an error or did not answer within `SEMANTIC_TIMEOUT`,
150 ms (`crates/margincode-pack/src/score.rs`); the rows do not say which of the two. The pack
then falls back to Postgres full text over the records. The start pack is the first pack each task
asks for (the answer to `POST /v1/tasks`, asked before the task's records are embedded, as in a
real session), so the semantic layer missed on its first request in up to half the tasks of a
cell and answered in time on the hook pack, asked after the embedding wait. It made no difference to the
lesson here: in every task the start pack shows the lesson at the same tier on E as on K, and no
start receipt lists an item with reason `fts`. On a host without a GPU the first request may miss
more often; that is not measured.

**The "start / hook" columns of `analysis.md` count something else than "in full".** They are the
tasks whose task-start pack and hook pack show the lesson at any tier, a 70-character `handle`
included, and they leave out the pre-read answer. "In full" leaves out the handle and adds the
pre-read answer. So K's original-goal anchored cells are 4 / 4 (start / hook) and 10 in full: in
6 tasks K shows the lesson only when the agent reads the file it is anchored to. E's hook pack
shows it in 10 and 9 of those tasks (9 at the `summary` tier in each), which is where embeddings
bring the lesson forward in the pack rather than only at the pre-read. In the other direction, E's
reworded unanchored cells are 0 / 4 and 0 / 2 but 1 in full: most of those hook-pack appearances
are handles (3 of 4 and 1 of 2). And E's 9 and 3 in full on the reworded anchored cells all come
from pre-read answers: its hook pack has the lesson at neither the `summary` nor the `full` tier
in any of those 20 tasks.
The start columns are the same on K and E in every cell (4, 4, 0, 0, 2, 0, 0, 0).

**Code: K names 12 of 14 relevant files with the reworded goals, E 14 of 14.** With the original
goals both name 14 of 14. The two that K misses are the same in all four reworded cells: one of
`relay-customer-region`'s two files and one of `relay-store-count`'s three. Without a semantic
layer, code comes in by the goal's words (BM25, `search_code_lexical`); a goal reworded to avoid
the note's words also lost some of the code's.

**Why K shows no unanchored note: K does no text lookup of records.** DESIGN.md ("What the code
does without a semantic layer") reads it from the code: with no semantic layer, `gather` starts
no semantic search and `apply_semantic` returns at once, so records enter the pack only
structurally (the task's own, and those anchored to its files and to symbols up to two hops away),
and the full-text fallback over records runs only when a configured semantic search fails. An
unanchored note has no structural way in, which is the 0 of 10 in both unanchored K cells. A
keyword lookup of records on K (full text on the goal, as the fallback already does) might recover
the original-goal unanchored cells, where the goal shares words with the note. It cannot help the
reworded ones, by construction: their goals share no search word with the note. This is a
hypothesis for a follow-up change to test, not a result of this run.

## After the run: a fix, replayed unregistered

A later change tests that hypothesis: with no semantic layer, a pack now also asks Postgres full
text for other tasks' records that share any one of the goal's search words
(`search_records_any_word`). [`AFTER-FTS.md`](AFTER-FTS.md) replays the K side only, before and
after the change, in a development container, not the registered run's machine; it is not
registered and not part of the result above, which stays as written. Original-goal unanchored
notes shown in full went from 0 to 8 of 10 at both N = 0 and N = 500; the other in-full counts
and the files named did not change. The costs it states: the hook pack's latency, median of the
cells' medians, went from 150.9 ms to 217.0 ms, and in the reworded anchored N = 0 cell two
tasks' hook packs lost the anchored lesson to other records that share the goal's words (the
count held at 9, through the pre-read answer).

## Limits

- **Ten tasks on one small Python repository** (tallyho), each with one lesson written for the
  benchmark, and template noise with one seed.
- **One run per cell**, no variance estimate. Packs are deterministic for a given state, but the
  embedding wait and the 150 ms timeout are not, so an E cell could differ on a rerun; by how much is
  not measured.
- **One embedder** (`embeddinggemma-2` on Ollama) and one Qdrant version.
- **The reworded goals were built with our own tokenizer** (`margincode_pack::lexical`): "shares
  no search word" is by that rule, and the goals hide some API names the hidden tests call.
- **Delivery, not agent success.** A note shown in full is a note the agent was given, not one it
  read or used.
- **Latency on one PC with a GPU**, in Docker Desktop on WSL2; not the Cloud's CPU-only launch
  host. `meta.txt` does not record the build profile (RUN.md builds `--release`).
- **K was seen before PREREG.md**, in a development-container smoke run of the commands, as
  PREREG.md states; the rule compares only the registered runs.

## Deviations (2026-12-14)

Found by comparing `meta.txt` and the logs with [`RUN.md`](RUN.md) after the run. The plan is not
changed; these are recorded here.

- **Everything ran in containers.** RUN.md runs the two daemons on the host and Ollama there
  (`ollama pull`). The run had the daemons and the bench in `rust:1.97.1` containers, Postgres,
  Qdrant and Ollama in containers too, all in Docker Desktop on a Windows 11 host, sharing one
  network namespace, so the addresses and ports are RUN.md's (the daemons' start-up logs show
  `127.0.0.1:7451` and `:7452`, Qdrant `:6354`, Ollama `127.0.0.1:11434`).
- **Ollama ran on a GPU** (NVIDIA GeForce RTX 4070 SUPER), in the `ollama/ollama:0.40.14` image.
  RUN.md does not name a GPU. E's latency and timeouts are affected (see Setup and the degraded
  starts above).
- **The model came from an existing Ollama volume**, not from a fresh `ollama pull`; `meta.txt`
  gives its digest, `f4981a15b998`.
- **`meta.txt` has two lines RUN.md's block does not write** (`setup:` and `operator notes:`), and
  its `ollama:` line names the image; they were added by the operator.
- **Not everything else was idle.** RUN.md asks for nothing else heavy during the runs; the
  operator notes that no build or test suite ran, but a code-review CLI was open on the Windows
  host at times (light load).
- **The build is `d30cec5`, the results commit sits on `f1cf5b3`.** RUN.md builds "main after
  PREREG.md merged", which is `d30cec5`; `main` then moved on. Between the two, nothing changed
  under `bench/`, `crates/margincode-bench`, `crates/margincode-pack` or
  `crates/margincode-semantic`, and in `crates/margincode-daemon` only a test file. This one is not
  a deviation, noted so the two commits are not confused.
