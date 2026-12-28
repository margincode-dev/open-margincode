# Variants of the relay set (no-embeddings cell)

Three sets made from the ten tasks of [`..`](../README.md) for
[`bench/results/2026-12-no-embeddings`](../../results/2026-12-no-embeddings/README.md), which asks
whether the right note reaches an agent's start pack with and without embeddings:

| set | goal | the task's own lesson |
|---|---|---|
| [`bench/tasks-relay`](../README.md) (`original`) | as written | anchored on its code (`pool/notes.toml`) |
| [`bench/tasks-relay-reworded`](../../tasks-relay-reworded/README.md) | reworded | anchored |
| [`bench/tasks-relay-unanchored`](../../tasks-relay-unanchored/README.md) | as written | no anchor at all (`pool/notes-unanchored.toml`) |
| [`bench/tasks-relay-reworded-unanchored`](../../tasks-relay-reworded-unanchored/README.md) | reworded | no anchor at all |

Noise is not part of a set: `--noise N` adds it at run time, anchored on the repo's files as
always, so the noise notes are the same in every set.

`make_sets.py` writes the three directories and `pool/notes-unanchored.toml` from tasks-relay,
`pool/notes.toml` and `goals-reworded.toml`; `make_sets.py --check` says whether the committed
files are what it writes. Do not edit the generated files.

## Reworded goals

Each goal in `goals-reworded.toml` asks for the same job as the original and shares **no search
word** with the task's own lesson (summary and body). A search word is what
`margincode_pack::lexical::goal_terms` yields from the goal (identifier-aware words of three
letters or more, no stop words, no bare numbers), folded as `relevance.rs` folds plurals; it is
compared with the folded `lexical::words` of the lesson. That is the packer's own word match,
so with these goals the lesson scores nothing by words, and only an anchor near the task's code or
embedding similarity can bring it up.

A reworded goal also names no file or symbol the lesson is anchored on unless the original goal
names it. Where the original names an API whose name shares a word with the lesson
(`CouponBook.remove`, `Ledger.record_refund`, `Quote.line_taxes`, `Money.format_plain`,
`Repository.next_order_id`, `Product.slug`, `Quote.split`, the store's `count`), the reworded goal
describes it instead of naming it. The hidden tests are unchanged and still call those names, so
these goals are fit for the free replay (`first-packs`, no agent) and **not as they stand for a
paid run**: an agent could do the job and miss the name the test calls. A paid run on this set
would first need its goals to name the API by some other way, registered separately.

The crate test `relay_variants` (`crates/margincode-bench/tests/relay_variants.rs`) checks, on
the committed sets: zero shared search words per reworded task (and at least one for each
original goal, so the check bites); no new anchor name in a reworded goal; and that each variant
spec is tasks-relay's spec but for its goal and its lessons' anchors (repo, base, relevant files,
local tests, dead ends, relay pair, the lessons' kind, summary and body).

## Unanchored lessons

The lessons in `pool/notes-unanchored.toml` have no `path` and no `symbol`, so the harness seeds
each as a record with **no anchor at all** (the pool format allows a note without a path since
this cell; `seed_relay_records` then posts `anchors: []`, which the daemon accepts). That is the
cleanest form of "not anchored near the task": nothing structural ties the lesson to any file, so
the pre-read hook (records anchored to the file being read) never shows it, and the pack can
reach it only by text: embedding similarity, or full text when a configured semantic search
fails. The other form, an anchor on a file the task does not touch and that is not one ref-hop
from its files, would depend on tallyho's reference graph and is not needed when no anchor is
possible. In the `notes` arm's `NOTES.md` such a note's heading is `## attempt` with no location.
