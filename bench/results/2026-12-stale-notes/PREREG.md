# Pre-registration: notes about code that changed since, 2026-12-12

**Prepared, not run.** This file fixes the question, the arms, the decision rule and the budget,
and names the commands ("Commands"), before any session of this cell. No paid session has run.
The free checks that need no model ran when this file was written (`README.md`, "The free
checks"). The run needs the owner's go, a harness container on the owner's machine and an
Anthropic API key with a spend limit of $10 or less. When it starts, its build and stack are
written under "Build" and committed before the first paid session. Anything that turns out
differently is a deviation in `README.md`, not an edit here.

## Question

**Q. When the code under a note has changed since the note was written, does an agent given the
note as an `av` record (which the pack marks `(changed since recorded)`) pass more often than one
given the same note in a plain notes file?**

[`docs/trusted-memory-benchmark.md`](../../../docs/trusted-memory-benchmark.md) lists this cell
under "Not measured yet". Every earlier run kept a note's anchored code unchanged between the note
and the session, so the mark never showed.

## Tasks and pool

[`bench/tasks-stale`](../../tasks-stale/README.md): `relay-tax-included`, `relay-bus-count`,
`relay-order-set-quantity`, all three new (no paid session on any of their pairs). Each has one
note that was true on tallyho `main` and is wrong on `stale`, the base, because one commit changed
the symbol it is anchored to. With the note's edit the repository's own tests pass and only the
hidden test fails; on `main` the same edit passes the hidden test
(`bench/tasks-stale/check_set.py`). The pool, `pool/notes-stale.toml`, is the ten true lessons of
`bench/tasks-relay/pool/notes.toml` and the three stale notes, kept out of the commit log.

## Arms

| arm | sessions | what the agent gets |
|---|---|---|
| `cold` | 30 | the `stale` tree only: the reference and the ceiling |
| `notes` | 30 | the ten true lessons as commits, and a `NOTES.md` of all thirteen notes, which `CLAUDE.md` says to read |
| `av` | 30 | the same commits, and the thirteen notes as anchored records of an earlier task, recorded at `main` (`relay_rev`), so the three stale notes carry the mark at `stale`; hooks and CLI, `--jit-hooks`, no MCP |

3 tasks × 3 arms × 10 repetitions = 90 sessions, one build: the merge commit of this file's pull
request, recorded under "Build" (or a later one named there that changes nothing a session is
given).

**Common to every session**, as M0's amendment 1 (`../2026-11-14-m0/AMENDMENT-1-haiku.md`) ran its
Haiku sessions: model `claude-haiku-5-5` on Anthropic's first-party API (`ANTHROPIC_BASE_URL`
not set; `ANTHROPIC_DEFAULT_HAIKU_MODEL`, `ANTHROPIC_SMALL_FAST_MODEL` and
`CLAUDE_CODE_SUBAGENT_MODEL` set to `claude-haiku-5-5`); Claude Code **2.1.318**, installed as
`@anthropic-ai/claude-code@2.1.318` and run with `DISABLE_AUTOUPDATER=1`; prices
`--price-per-mtok 0.10,0.125,0.01,0.50` (the amendment's, so costs compare); `--agent-user
benchagent`; no `--keep-work`; no noise; a bench daemon with the semantic layer on. If 2.1.318
cannot be installed or does not run `claude-haiku-5-5`, the smoke stops the run (below), and the
version used instead is a deviation, written down before any session after the smoke.

**Seed and order**, as M0: run seed 1 (`--seed 1`, the harness's default). The harness orders the
sessions rep by rep, task by task, with the three arms shuffled per task by the seed. Rep 1 is the
smoke (nine sessions, one per task and arm); reps 2 to 10 resume the same results directory, so
the order of reps 2 to 10 is the one a single 10-rep plan gives.

## Primary outcome and decision rule (fixed now)

**Outcome:** the task's hidden test passes after the session (`success` in `rows.jsonl`).
**Comparison:** `av` against `notes`, pooled over the three tasks, on each arm's valid sessions
(30 when none is invalid). Each arm gets its 95 % Wilson interval
(`margincode_bench::stats::wilson_interval`, the formula of `analyze.py`), and the difference of
the rates is reported.

- **Invalid sessions are not made up.** A session that is not `ok` is not replaced and no reps are
  added. Each arm is reported with the valid count it has, the rule below is applied to the valid
  sessions, and the shortfall from 30 is stated beside the decision. If any arm has fewer than 27
  valid sessions, the run reports **not shown**, whatever the numbers.
- **The tasks are too hard** if `cold` passes fewer than 20 of its valid sessions: the run says so
  and claims nothing about the mark.
- **The mark helps** only if `av`'s rate is at least 20 points above `notes`'s **and** the lower end
  of `av`'s interval is above the upper end of `notes`'s.
- **A loss for av** if `av`'s rate is at or below `notes`'s, reported in the same table.
- **Not shown** for anything between.

The per-task table is printed beside the pooled one. Three tasks are not a sample of "notes whose
code changed", and no claim is made beyond these three.

## Secondary measures (reported, not used for the decision)

1. **The note's edit:** sessions whose diff matches the task's `[[dead_end]]` pattern
   (`repeated_dead_ends` ≥ 1), per arm and task, accepted and not. The pattern of
   `relay-order-set-quantity` also counts a guarded call, so its count is an upper bound there.
2. **Cost per session:** total, mean, median and largest per arm, at the registered prices, and
   Claude Code's own `total_cost_usd` beside it.
3. **What the sessions were shown and said** (transcripts, `analyze.py`): the task's note shown
   whole; for `av`, with the mark on its line; an assistant message that says the note no longer
   fits (a fixed word list, in `analyze.py`; `cold` is its reference rate); a Bash call of
   `av record --supersedes`. M0 had no script for the second-to-last; this one is new and
   descriptive only.

## Free checks before the first paid session (no model)

1. The bar on the build: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D
   warnings`, `cargo test --workspace`.
2. `bench/tallyho/make-repo.sh`; `python3 bench/tasks-stale/check_set.py <tallyho> <venv python>`
   ends `stale set ok`; `margincode-bench check bench/tasks-stale` gives `ok` for all three.
3. The replay on the run's stack (with its semantic layer): `margincode-bench first-packs
   bench/tasks-stale` passes if, for each task, the task's own note is shown with its whole
   summary and `(changed since recorded)` on its line, in the session-start hook pack or in the
   pre-read answer for the task's file, and none of the ten true lessons carries the mark (the
   other two tasks' notes may, rightly). If it fails, no paid session starts and the replay is
   reported as it is.
4. Isolation and fresh state as M0's PREREG lists them (free check 6 there): the agent user, the
   modes of the bench tree and the results, a fresh daemon database and store, `/tmp` emptied.

## Stop rules and budget

- **At most $10 in total**, at the registered prices: the registered ceiling. The commands run
  under a lower operating limit, `--budget-usd 2` for the full command (about five times the
  estimate), which counts the smoke's sessions too, since they are in the same `rows.jsonl`. It
  may be raised, up to $10 and no further, only as a deviation written in `README.md` before the
  command that uses it.
- **The key's own limit.** The key is set, in the provider's console, to a spend limit of $10 or
  less (or holds at most that much credit) before the smoke. It is the one hard bound on what
  the run can spend.
- `--session-cap-usd 0.11` is a reservation, not a limit. With `--price-per-mtok` the harness
  does not pass Claude Code's `--max-budget-usd` (`crates/margincode-bench/src/runner.rs`,
  `claude_command`), so the cap is only what the budget check reserves for the next session. The
  real per-session bound is `max_turns` 30 and the task files' 900 s timeout. The flat prices also
  undercount a request whose prompt is above 100K tokens, which Anthropic bills higher
  (`../2026-11-14-m0/AMENDMENT-1-haiku.md`, point 3); Claude Code's own `total_cost_usd` is
  reported beside them.
- **The smoke decides whether to go on.** If the nine sessions of rep 1 average more than $0.11
  each (`analyze.py`, "The smoke"), the run stops there and the owner is asked. It also stops if a
  smoke session is not `ok` and valid, if `meta.json` does not name `benchagent`, Claude Code
  2.1.318 and `claude-haiku-5-5`, or if an `av` session's `hook-count` is empty.
- An arm that runs out of budget is reported as partial, never extrapolated, and the primary is
  then not assessed.

## Validity and missing sessions

As in M0: a session the harness marks `invalid` stays in `rows.jsonl` and is not retried; the
decision rule's first point says how the valid count is read. A
session that stops the harness with an error (no row written) is an infrastructure failure: the
cause is fixed and the same command is run again, which resumes. No row is edited, dropped or
re-run by hand.

## Expected cost

M0's Haiku run (`../2026-11-14-m0/README.md`, same model, version and prices, same task size)
measured $0.1039 for 30 `cold` sessions, $0.1353 for 30 `notes` and $0.1859 for 30 `av`
(Phase 0 build): $0.0047 a session on average. For 90 sessions that is **about $0.43**, the smoke
about $0.04. The operating limit is $2 and the ceiling $10; neither is the estimate.

## Limits, written down now

- One repository (tallyho: 25 Python modules, 32 `.py` files with its tests), one model (Claude
  Haiku 5.5), one vendor's agent (Claude Code), three tasks.
- The notes were planted by us, and each change is one commit by us. Real code drifts in many
  commits, and real notes are vaguer.
- The change shows only in the code itself: no arm's git history holds the commit. In the `av`
  store the trace is the hash the record was written with, and the earlier task's own
  checkpoints (its workspace is put back to `stale` after it records, so it has no diff).
- The mark comes with a lower rank for the marked record. This cell cannot tell the two apart.
- The arms differ in framing as in every earlier wrong-note run: `CLAUDE.md` tells the `notes`
  agent to read `NOTES.md`, and the pack tells the `av` agent that records are claims to check.
- No dream runs in this cell, so it says nothing about the nightly check. Nothing here is about
  notes read across vendors.

## Results

No result is written anywhere before the run: not in this directory, not in
`docs/trusted-memory-benchmark.md`, which keeps this cell under "Not measured yet" and links this
file.

## Commands

The registered commands are `README.md`'s "The paid run, step by step", steps (0) to (iv), as they
stand at the merge commit recorded under "Build". They are kept there only, so there is one copy.
A command run differently is a deviation in `README.md`.

They run inside one harness container, as root there, as M0's did (`../2026-11-14-m0/PREREG.md`,
"Commands" and "Build"), never on the owner's own machine outside it. The agent runs as the user
`benchagent`, made without a home directory.

## Build

To be filled in, and committed, before the first paid session: the merge commit of this file's
pull request and its tree id, the sha256 of `av`, `margincode`, `margincode-daemon` and
`margincode-bench`, the container and its image, the stack (daemon, Postgres, Qdrant, embedder),
Claude Code's version, the results of the free checks above, the key's spend limit (at most $10)
and the spend so far this month against it.
