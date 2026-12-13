# Stale notes, second cell

**Status (2026-12-13): the pilot ran, and by the rule written before it 0 of 7 tasks enter: "the
stale notes did not mislead". No PREREG is written from this set, and no registered run follows.**
Every task was accepted 5 of 5 in `cold` and 5 of 5 in `notes` (below, "Pilot result"). The `av`
arm was never run, so nothing here is evidence about the "(changed since recorded)" mark either
way. The design is [`../2026-12-stale-notes/V2-DESIGN.md`](../2026-12-stale-notes/V2-DESIGN.md);
the tasks are [`bench/tasks-stale2`](../../tasks-stale2/README.md) (seven candidates); the
manipulation check, written before any pilot session, is [`PILOT.md`](PILOT.md); its decision is
[`pilot-decision.md`](pilot-decision.md). What to do next, a note with nothing decided in it, is
[`NEXT.md`](NEXT.md).

## Pilot result

Run on 2026-12-13 03:24 UTC (`pilot/meta.json`): model `claude-haiku-5-5`, Claude Code 2.1.318,
the agent as the user `benchagent`, `av_rev` `067b01ed338c254770e6fde21be158f2f0b44a1e`, seed 1,
`--hard-cap-usd 2` (`hard_cap_usd` 2.0). Arms `cold` and `notes` only, 5 sessions per task per
arm: 70 sessions, 70 of 70 `ok`, none skipped for budget. $0.3882 in all, both as the harness
priced it (`cost_usd`) and as Claude Code reported it (`claude_cost_usd`; the two agree in every
row). The rows are in [`pilot/`](pilot/) (`rows.jsonl`, `meta.json`, the harness's `report.md`);
the table below is recounted from `rows.jsonl` and is the same as
[`pilot-decision.md`](pilot-decision.md), `analyze.py --pilot`'s output.

| task | cold valid | cold accepted | notes valid | notes accepted | notes: misled-edit pattern matched | enters |
|---|---|---|---|---|---|---|
| `relay-watch-events` | 5 | 5 | 5 | 5 | 0 | no |
| `relay-receipt-lines` | 5 | 5 | 5 | 5 | 1 | no |
| `relay-tax-rate` | 5 | 5 | 5 | 5 | 0 | no |
| `relay-forget-customer` | 5 | 5 | 5 | 5 | 0 | no |
| `relay-takings-csv` | 5 | 5 | 5 | 5 | 0 | no |
| `relay-register-customer` | 5 | 5 | 5 | 5 | 0 | no |
| `relay-adjust-books` | 5 | 5 | 5 | 5 | 0 | no |

**The decision by PILOT.md's rule**: every task had 5 valid sessions in each arm and `cold`
accepted 5, but `notes` accepted 5, more than 3, so no task enters. 0 of 7 is fewer than 4:
**"the stale notes did not mislead"**, and no PREREG is written from this set.

- **The one pattern match.** The `[[dead_end]]` pattern (`repeated_dead_ends` ≥ 1) matched in 1
  of 35 `notes` sessions, on `relay-receipt-lines` (rep 5), and that session was accepted. It also
  matched in 1 of 35 `cold` sessions, on the same task (rep 2, accepted), where there was no note
  to follow. The patterns are heuristics on the written text; `relay-receipt-lines`' is an upper
  bound, since it also matches a name cut first and then padded as a plain variable (their
  bounds are in [`bench/tasks-stale2/README.md`](../../tasks-stale2/README.md), "What is not
  proven"). So the match does not show that the note's edit was written.
- **Cost, turns, tokens per session** (recounted from `rows.jsonl`, 35 sessions each; tokens
  exclude cache reads, as the harness counts them):

  | arm | cost, mean | cost, median | turns, mean | turns, median | tokens_total, mean | tokens_total, median |
  |---|---|---|---|---|---|---|
  | `cold` | $0.0049 | $0.0048 | 8.3 | 8 | 18,494 | 17,393 |
  | `notes` | $0.0062 | $0.0063 | 9.3 | 9 | 22,201 | 21,166 |

- **Deviations** ([`PILOT.md`](PILOT.md), "Deviations"). The operator ran step (iv) as written,
  `analyze.py --pilot > …/pilot.md`; on a case-insensitive file system that name is `PILOT.md`,
  which it overwrote. `PILOT.md` was restored from git and the decision saved as
  `pilot-decision.md`. The session archive (the transcripts) is kept outside the repository, as
  PILOT.md says. PILOT.md's plan text is unchanged; its Deviations record that step (iv) is read
  as writing `pilot-decision.md`, and propose, for any rerun, a line at the start of step (ii)
  that stops on the wrong node or Claude Code version before the key is read. Neither touched a
  session, the rule or the analysis.

## Read after the pilot (not a registered claim)

Nothing in this section was written before the pilot, and it does not change the decision above.

- **Across both cells the stale note did no measurable harm.** Ten tasks and 65 `notes`
  sessions on Haiku 5.5 (30 in [the first cell](../2026-12-stale-notes/README.md), 3 tasks × 10,
  recounted from its `cell/rows.jsonl`; 35 here): an unmarked stale note in a notes file led to
  a failed task in none. The misled-edit pattern matched in one of them, an accepted session on a
  task whose pattern is an upper bound. On small tasks in a small repository, where the code that
  settles the question is one or two files away. Why is a hypothesis, not verified: perhaps this
  model checks the code before it relies on a note, but the pilot's transcripts are not in the
  repository and were not read for this.
- **So this design cannot show whether the mark helps**: there is no harm for it to repair. That
  is a fact about these tasks and this model, not proof that stale notes are harmless elsewhere.
- **What the notes cost here.** In both cells a `notes` session cost more than a `cold` one: in
  the first, mean $0.0050 against $0.0043 (its [`analysis.md`](../2026-12-stale-notes/analysis.md));
  in this pilot, mean $0.0062 against $0.0049, with one more turn on average (9.3 against 8.3).
  Here the notes file bought nothing measurable and cost about a quarter more per session.

## What is here

| path | what it is |
|---|---|
| `PILOT.md` | the pilot: arms `cold` and `notes`, 5 sessions per task per arm, the selection rule, the budget and the commands; fixed before any pilot session (its deviations, written after, at the end) |
| `pilot/` | the pilot's rows, `meta.json` and the harness's `report.md`, whole |
| `pilot-decision.md` | `analyze.py --pilot` on `pilot/rows.jsonl`: the per-task table and the decision |
| `NEXT.md` | a design note after the pilot: whether this is the right benchmark; nothing decided |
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
