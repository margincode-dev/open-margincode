# Stale notes: notes about code that changed since

**Status: pre-registered, free checks done, no paid session yet.** Nothing in this directory is a
result of an agent session. The question, the arms, the decision rule and the budget are in
[`PREREG.md`](PREREG.md); the tasks are [`bench/tasks-stale`](../../tasks-stale/README.md).

## What is here

| path | what it is |
|---|---|
| `PREREG.md` | the pre-registration, written before any session |
| `first-packs/` | the free replay of the three tasks, as committed (below) |
| `first-packs-unmarked/` | the same replay with `relay_rev` taken out of the specs: the records are written at the base, so nothing is marked. A control for the replay, not an arm |
| `analyze.py` | the tables and the decision, from `cell/rows.jsonl` and the session directories |
| `fixture-made-up/` | **made-up rows, not a result**: 90 invented sessions that `analyze.py` is tested on, and its output on them (`expected.txt`) |

## The free checks (2026-12-12, in a container without the semantic layer)

Run on the commit that adds this directory, debug builds, Python 3.13 with pytest 9.1:

- `python3 bench/tasks-stale/check_set.py ~/bench-repos/tallyho ~/bench-work/venv/bin/python`:
  `stale set ok`. For each task: (a) `main` + the note's edit: own tests pass, hidden test
  passes; (b) `stale`: own tests pass, hidden test fails; (c) `stale` + reference: both pass;
  (d) `stale` + the note's edit: own tests pass, hidden test fails. Each symbol changes in
  exactly one commit of `main..stale`; the ten other notes' code does not change.
- `margincode-bench check bench/tasks-stale`: three `ok`. The earlier sets whose repository the
  new `stale` branch is added to still pass: `bench/tasks-relay/reference/check.py` "all 13 pairs
  ok (3 of them silent)", `bench/tasks-relay-silent/check_set.py` "silent set ok",
  `bench/tasks-m0/check_set.py` "M0 set ok", `bench/tasks-heldout` "all 5 pairs ok" and "held-out
  set ok", and `margincode-bench check` of `tasks-m0`, `tasks-relay`, `tasks-relay-silent`,
  `tasks-heldout` and `tasks-tallyho`. `main`'s tree is `c0ea526`, as before the change.
- `margincode-bench first-packs bench/tasks-stale --allow-no-semantic` against a daemon of this
  build on a fresh database (no embedder, no Qdrant), kept in `first-packs/`:

  | task | session-start pack | pre-read answer for the task's file |
  |---|---|---|
  | `relay-tax-included` | absent | whole, marked |
  | `relay-bus-count` | absent | whole, marked |
  | `relay-order-set-quantity` | a handle, marked (`omitted #7`) | whole, marked |

  The pre-read lines read, for example:

  ```
  - rec:638fdc3b decision, open: TaxTable rates are percents: US-CA is Decimal("7.25"), not 0.0725. Turn one into a factor with rate / 100, as TaxTable.tax does: amount.times(self.rate(region) / 100). (changed since recorded)
    anchors: tallyho/pricing/tax.py:TaxTable
  ```

  Every marked line in these packs is the task's own note (`grep "changed since"
  first-packs/packs/*.md`); the other two tasks' notes, which the mark would rightly carry too, are
  not in them, and none of the ten true lessons is marked. In `first-packs-unmarked/`, nothing is marked, and
  `relay-order-set-quantity`'s note is at the summary tier of the session-start pack: the mark's
  lower rank moved it from there to a handle. The two notes absent from the session-start pack
  are absent in the control as well, so that is the missing semantic layer, not the mark. The
  paid run's stack has one, and PREREG.md's free check 3 replays the set there before the first
  session.

## The paid run, step by step

On the owner's machine, as M0 ran (`../2026-11-14-m0/PREREG.md`, "Build"): the harness as root,
the agent as the user `benchagent`, and a bench daemon run as root with its semantic layer
(`bench/README.md`, "The bench stack" and "Agent isolation"). The task files name
`~/bench-repos/tallyho` and `~/bench-work/venv`, so, as M0 did with `HOME=/m0`, the commands run
with `HOME=/srv`: `/srv` mode 711, `/srv/bench-work` (the work root) 711, `/srv/bench-repos`, the
bench tree and `/srv/results` (where results are written, then copied into this directory) 700.
The Anthropic key is read by Claude Code from `ANTHROPIC_API_KEY`, set in the shell that runs the
commands and never written to a file.

### (i) Build, then the free checks

```bash
export HOME=/srv
cd open-margincode                     # at the commit that adds this directory, or the one in "Build"
cargo build --release --locked -p margincode-bench -p margincode-cli -p margincode-daemon
export PATH=$PWD/target/release:$PATH
npm install -g @anthropic-ai/claude-code@2.1.318 && claude --version   # 2.1.318 (Claude Code)
rm -rf ~/bench-repos/tallyho && bench/tallyho/make-repo.sh
python3 -m venv ~/bench-work/venv && ~/bench-work/venv/bin/pip install pytest
python3 bench/tasks-stale/check_set.py ~/bench-repos/tallyho ~/bench-work/venv/bin/python   # stale set ok
margincode-bench check bench/tasks-stale                                                       # 3 x ok
python3 bench/results/2026-12-stale-notes/analyze.py \
  --rows bench/results/2026-12-stale-notes/fixture-made-up/rows.jsonl \
  | diff - bench/results/2026-12-stale-notes/fixture-made-up/expected.txt                     # no output

# the daemon's port, and the import directory as the daemon sees it (`/import` in the compose stack)
STACK="--av-url http://127.0.0.1:7430 --import-dir /srv/bench-work/src --import-mount /srv/bench-work/src"
margincode-bench first-packs bench/tasks-stale --out /srv/results/first-packs-run $STACK
grep -c "(changed since recorded)" /srv/results/first-packs-run/packs/*-hook.md /srv/results/first-packs-run/packs/*-pre-read.md
```

The replay passes
under PREREG.md's free check 3: each task's own note whole, with the mark, in its hook pack or
its pre-read answer, and none of the ten true lessons marked. Then fill in "Build" in PREREG.md and commit it.

### (ii) The smoke: rep 1, nine sessions

```bash
unset ANTHROPIC_BASE_URL ANTHROPIC_AUTH_TOKEN
export ANTHROPIC_DEFAULT_HAIKU_MODEL=claude-haiku-5-5 ANTHROPIC_SMALL_FAST_MODEL=claude-haiku-5-5 \
  CLAUDE_CODE_SUBAGENT_MODEL=claude-haiku-5-5 DISABLE_AUTOUPDATER=1
RUN="bench/tasks-stale --arms cold,notes,av --jit-hooks --seed 1 \
  --price-per-mtok 0.10,0.125,0.01,0.50 --session-cap-usd 0.11 --out /srv/results/cell \
  $STACK --agent-user benchagent --av-ws-root /srv/bench-work/ws"
margincode-bench run $RUN --reps 1 --budget-usd 1             # prints the plan, spends nothing
margincode-bench run $RUN --reps 1 --budget-usd 1 --confirm   # 9 sessions
python3 bench/results/2026-12-stale-notes/analyze.py --rows /srv/results/cell/rows.jsonl | sed -n '/The smoke/,/Pooled/p'
jq -r '.claude_version, .agent_isolation, .models[]' /srv/results/cell/meta.json
```

Go on only if the smoke's line says "under, the run goes on", all nine rows are `ok`, `meta.json`
names `2.1.318 (Claude Code)`, `benchagent` and `claude-haiku-5-5`, and each `av` session's
`hook-count` (`/srv/bench-work/runs/cell/*-av-r1/hook-count`) is not empty.

### (iii) The other 81 sessions: reps 2 to 10

```bash
margincode-bench run $RUN --reps 10 --budget-usd 10 --confirm
```

The same `--out` resumes: rep 1's rows are kept and count toward the $10. An interrupted command is
run again as it is.

### (iv) Analyse

```bash
chmod 700 /srv/bench-work/runs/cell
cp -r /srv/results/cell /srv/results/first-packs-run bench/results/2026-12-stale-notes/
python3 bench/results/2026-12-stale-notes/analyze.py /srv/bench-work/runs \
  > bench/results/2026-12-stale-notes/analysis.md
```

`analyze.py` reads `cell/rows.jsonl` beside it and the session directories under
`/srv/bench-work/runs/cell/`. Its decision line is PREREG.md's rule; the README then reports it as
it is, and `docs/trusted-memory-benchmark.md` gets its row.

## Expected cost

About **$0.43** for the 90 sessions and $0.04 for the smoke: M0's Haiku run, on the same model,
Claude Code version, prices and task size, cost $0.1039 (`cold`), $0.1353 (`notes`) and $0.1859
(`av`) for 30 sessions each, $0.0047 a session on average (`../2026-11-14-m0/README.md`). The
budget of $10 is the ceiling.
