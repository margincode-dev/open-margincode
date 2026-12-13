# How well does av deliver notes without embeddings?

Written 2026-12-13, before any run on the E daemon. Free: no model, no agent, no money.

## The question

The owner asked: "How is the performance WITHOUT embedding". The Cloud launches on a local
embedder (Ollama, `embeddinggemma-2`, 512 dimensions); the Free, own-machine path may run with no
semantic layer at all. What does an agent lose at task start when there is none?

## What is already measured (not redone here)

Code retrieval, E1 offline packs on 42 tasks (`bench/retrieval`), with no semantic layer
([`2026-11-04-no-semantic`](../../retrieval/results/2026-11-04-no-semantic/report.md)) and with
`embeddinggemma-2` ([`2026-11-05-embeddinggemma-2`](../../retrieval/results/2026-11-05-embeddinggemma-2/report.md)).
The `pack` rows, all tasks, copied from the two reports (no semantic / embeddinggemma-2):

| budget | files_code | symbols_sig | symbols_body | files_named | gold_share |
|---|---|---|---|---|---|
| 800 | 0.69 / 0.67 | 0.44 / 0.47 | 0.09 / 0.08 | 0.94 / 0.96 | 0.09 / 0.05 |
| 2000 | 0.83 / 0.80 | 0.53 / 0.59 | 0.33 / 0.29 | 0.94 / 0.96 | 0.21 / 0.18 |

Reruns differ by about ±0.02 ([`bench/retrieval/README.md`](../../retrieval/README.md)). On code
the two are close. With embeddings minus without, at 800 tokens: `files_code` −0.02,
`symbols_sig` +0.03, `symbols_body` −0.01, `files_named` +0.02, `gold_share` −0.04; at 2000:
−0.03, +0.06, −0.04, +0.02, −0.03. Only a few of these are past the noise, and they go both ways. The embeddinggemma-2 run marked 8 of 168
packs degraded (semantic search timed out); the no-semantic run 0. That set has no records, so it
says nothing about notes.

Notes, free replay: [`2026-11-first-pack`](../2026-11-first-pack/README.md) measured whether each
relay task's own lesson reached its hooks, **with** a semantic layer (TEI, `bge-small-en-v1.5`),
at N = 0, 50 and 500 noise notes, and the packer has changed since. No replay has compared the
same tasks with and without a semantic layer, with goals worded unlike the note, or with notes
anchored nowhere near the task. Pack latency with and without embeddings is not measured either.

## What the code does without a semantic layer (read 2026-12-13, at `067b01e`)

- `av search` is always Postgres full text, embeddings or not: the route `search`
  (`crates/margincode-daemon/src/api.rs:1315`) calls `search_records_fts` (line 1321) and nothing
  else.
- Packs: `gather` (`crates/margincode-pack/src/assemble.rs:570`) starts the semantic search only
  when both a semantic layer and a query exist (`(Some(sem), Some(q))`, line 587; else `None`,
  line 591). `apply_semantic` (line 1451) returns at once on `None` (line 1460): **with no
  semantic layer configured there is no text lookup of records at all.** Records then enter the
  pack only structurally: the task's own, and those anchored to the files the task starts from
  and to symbols up to two hops away (`records_anchored_to`, line 1137); they are ranked partly
  by their words against the goal (`lead_goal_matches`, line 677, and `relevance.rs`,
  `word_scores`, line 28). The full-text fallback for records (reason `"fts"`, line 1475) runs
  only when a configured semantic search fails or times out, and the pack is then marked
  degraded (`"semantic"`, line 1463).
- Code without a semantic layer still has full-text (BM25) search on the goal's words
  (`search_code_lexical`, `apply_lexical`), which is why the code rows above are close.
- One more, found while checking: the pre-read hook (`Packer::records_at`,
  `crates/margincode-pack/src/packer.rs:502`) shows only records anchored to the file being read,
  ordered by `goal_relevance` (line 630): the words always, embedding similarity when the
  semantic layer answers within its timeout (line 645).

So without embeddings, a note reaches the start pack only by its anchor, and a note whose words
differ from the goal gets no help from its words. With embeddings a note can come in by meaning.
This cell measures how much that matters on ten tasks.

## The cell

The ten true-lesson relay tasks of [`bench/tasks-relay`](../../tasks-relay/README.md) (the same
ten tasks as `tasks-relay-scale`, with the ten-lesson pool, so that `--noise N` sets the noise:
N = 0 is possible). Three variants are generated from it
([`bench/tasks-relay/variants`](../../tasks-relay/variants/README.md)):

- **goal** `original` (as written) or `reworded`: the same job in words that share no search word
  with the task's own lesson, by the packer's own tokenizer, checked by a crate test;
- **lesson** `anchored` (as written) or `unanchored`: the task's own lesson seeded as a record
  with no anchor at all;
- **noise** N = 0 or 500 notes from `--noise N --noise-seed 1` (anchored on tallyho's files,
  relevant files included, as in every earlier sweep);
- **daemon** K (no semantic layer: no `AV_QDRANT_URL`) or E (Ollama `embeddinggemma-2` and
  Qdrant).

2 × 2 × 2 × 2 = 16 `margincode-bench first-packs` runs of 10 tasks each. Each sets the task up as
`run --arms av` does (scrubbed base tree, relay commits, the pool and the noise as an earlier
task's records), waits for the repo's embeddings on E, and asks the daemon what the hooks would
print: the session-start pack (budget 800, `code=signatures`, with map) and the pre-read answer
for each of the task's `relevant_files`. No agent starts.

## Metrics, per run (out of 10 tasks)

- **Lesson shown in full** (primary): the hook pack at the `summary` or `full` tier, or a pre-read
  answer (`FirstPack::in_full`). A `handle` is cut to 70 characters and does not count.
- Lesson shown in the pack at task start (the answer to `POST /v1/tasks`; on E it is asked before
  the records are embedded, as in a real session), and in the hook pack at any tier.
- Relevant files named in the hook pack (code must not be bought with notes).
- Packs marked degraded: the tasks whose task-start pack and hook pack say `degraded`. A degraded
  E pack got the full-text fallback for records that K never gets (above), so an E run whose hook
  pack is degraded `"semantic"` in any task is flagged beside its cell; the flag changes no
  outcome.
- Hook pack latency: the hook pack request timed 5 times per task (the one the row is read from,
  then the same query under fresh sessions after the pre-read answers); each value and the median
  are in `first-packs.jsonl`. Reported as the median and the slowest request per run.
- Embedding wait: how long the harness waited for the repo's outbox to drain before the hook pack
  (`index_wait_ms`; on K a single check).
- Whether the daemon had a semantic layer (`semantic`, from the daemon's outbox route); the
  analysis refuses a K run that says on or an E run that says off.

The decision rule is in [`PREREG.md`](PREREG.md).

## What this cell cannot show

- **It is not agent success.** A note shown in full is a note the agent was given, not one it
  read or used. Whether delivery changes accepted tasks is a paid question; see PREREG.md.
- **Ten tasks on one small Python repository** (tallyho), each with one lesson written for the
  benchmark, and template noise. A real repository's notes and goals differ.
- **One embedder** (`embeddinggemma-2` on Ollama) and one Qdrant version. Another embedder could
  rank differently.
- **The wording rule is our own tokenizer.** "Shares no search word" is by
  `margincode_pack::lexical`; a goal can still mean the same as its note (that is the point),
  and an embedder sees more than words.
- **The reworded goals hide some API names** the hidden tests call (see the variants' README), so
  they suit this replay, not a paid run as they stand.
- **Latency on one PC**, a release build, one run per cell; no pass or fail. Ollama's
  first request after loading the model may be slower; the harness's wait and the five repeats
  are what they are.
- The pack's tier depends on what else competes for the budget; one noise seed (1).
