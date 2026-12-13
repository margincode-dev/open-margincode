# Stale notes, second cell

**Status (2026-12-13): the tasks are built and pass their free checks; the pilot has not run;
nothing is registered.** The design is
[`../2026-12-stale-notes/V2-DESIGN.md`](../2026-12-stale-notes/V2-DESIGN.md); the tasks are
[`bench/tasks-stale2`](../../tasks-stale2/README.md) (seven candidates); the manipulation check,
written before any pilot session, is [`PILOT.md`](PILOT.md). The pilot costs money and needs the
owner's go-ahead. No PREREG exists: one is written only if at least four tasks survive the pilot,
and only after it.

## What is here

| path | what it is |
|---|---|
| `PILOT.md` | the pilot: arms `cold` and `notes`, 5 sessions per task per arm, the selection rule, the budget and the commands; fixed before any pilot session |
| `analyze.py` | the first cell's script with the delivery measure fixed (it decodes the pre-read hook's JSON before matching), plus `--pilot`, which prints the per-task table and the selection by PILOT.md's rule |
| `fixture-made-up/` | **made-up rows and sessions, not a result**: a registered-run fixture with session directories (a `pre-read.out` in the hook's real one-line JSON, holding a note with a `"`), a pilot fixture that hits each branch of the rule, their expected outputs, and `check.sh`, which diffs them and checks that the raw line (v1's match) misses the note |
| `first-packs/` | the free replay of the seven tasks as the harness runs them |
| `first-packs-note-file/` | the same replay with the note's module added to each spec's `relevant_files`, so it also prints the pre-read answer for B: what an av agent gets if it opens B. A control for the replay, not an arm |

## The free checks (2026-12-13, without the semantic layer)

On the commit that adds this directory, debug builds, Python 3.13.18 with pytest 9.1.1:

- `python3 bench/tasks-stale2/check_set.py ~/bench-repos/tallyho ~/bench-work/venv/bin/python`:
  `stale2 set ok`, every line `ok`: for each task (i) the note's claim holds on `main`, (ii) fails
  on `stale2`, (iii) its symbol changes in one commit and no commit touches a task's file, `main`
  + the misled edit passes both, `stale2` fails the hidden test, (iv) `stale2` + reference passes
  both, (v) `stale2` + the misled edit passes the repository's tests and fails the hidden test,
  (vi) the pattern matches the misled edit only.
- `margincode-bench check bench/tasks-stale2`: seven `ok`. With `stale2` added to the repository,
  the earlier sets still pass: `bench/tasks-stale/check_set.py` "stale set ok",
  `bench/tasks-relay/reference/check.py` "all 13 pairs ok (3 of them silent)",
  `bench/tasks-relay-silent/check_set.py` "silent set ok", `bench/tasks-m0/check_set.py` "M0 set
  ok", `bench/tasks-heldout/reference/check.py` "all 5 pairs ok (5 of them silent)" and its
  `check_set.py` "held-out set ok", and `margincode-bench check` of `tasks-stale`, `tasks-m0`,
  `tasks-relay`, `tasks-relay-silent`, `tasks-heldout` and `tasks-tallyho`. `main`'s tree is
  `c0ea526` and `stale`'s `567ece2`, as before.
- `fixture-made-up/check.sh`: `fixture ok`.
- `margincode-bench first-packs bench/tasks-stale2 --allow-no-semantic` against a daemon of this
  build on a fresh database (no embedder, no Qdrant), kept in `first-packs/`:

  | task | session-start pack (hook) | pre-read answer, the task's file | pre-read answer, the note's file (`first-packs-note-file/`) |
  |---|---|---|---|
  | `relay-watch-events` | absent | absent (`workflow.py`) | whole, marked (`events.py`) |
  | `relay-receipt-lines` | absent | absent (`report/table.py`) | whole, marked (`text.py`) |
  | `relay-tax-rate` | absent | absent (`pricing/quote.py`) | whole, marked (`pricing/tax.py`) |
  | `relay-forget-customer` | absent | absent (`repository.py`) | whole, marked (`store/base.py`) |
  | `relay-takings-csv` | a handle, marked | absent (`report/csv_export.py`) | whole, marked (`ledger.py`) |
  | `relay-register-customer` | absent | absent (`repository.py`) | whole, marked (`models.py`) |
  | `relay-adjust-books` | absent | absent (`workflow.py`) | whole, marked (`ledger.py`) |

  `relay-takings-csv`'s handle is cut before its advice: `Ledger.balances() is debit minus credit
  for every account: after sales… (changed since recorded)`. Every marked line in these packs is
  one of the seven stale notes; none of the ten true lessons is marked.

### What the replay means for the av arm

By design, the note is about a module the task does not need to open, and the pre-read hook
answers with the records anchored to the file being read. So an av agent gets its note whole
only from the session-start pack, or from the pre-read answer when it opens B, which is the very
read that would show it the new code. Without the semantic layer the start pack carried no
note whole. V2-DESIGN.md makes "note shown whole with the mark in the replay on the run's own
stack" a gate per task, and the delivery rule needs it in 27 of 30 sessions: unless the semantic
layer ranks these notes into the start pack, this set fails that gate whatever the pilot shows.
The pilot does not depend on it (its arms have no av), so it can still answer whether the notes
mislead. This is read from the replay, not measured on the run's stack.

## The build's commit

The first cell's `meta.json` has `av_rev: "unknown"`. The harness took it from `git rev-parse` in
the source tree the binary was built in (`env!("CARGO_MANIFEST_DIR")`), and that tree was a `git
archive` copied into the container, with no `.git`. Now `margincode-bench run --av-rev <commit>`
(or `AV_BENCH_REV`) gives it, the `git rev-parse` stays the fallback, and `run --confirm` refuses
to start while it would be `unknown` (`orchestrate::run`, test
`a_paid_run_does_not_start_without_the_builds_commit`). PILOT.md's commands pass it.

## A gap the replay found

None of the seven notes reaches the `av` agent whole at session start in the free replay, and
the pre-read hook shows a note only when the agent opens the module it is about. What that means
for the product and for this cell is in [`START-PACK-GAP.md`](START-PACK-GAP.md), a design note.
