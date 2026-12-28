# Stale notes: notes about code that changed since

**Status: run on 2026-12-12. Uninformative: every arm, `cold` included, was accepted 30 of 30
(a ceiling), so the tasks could not separate the arms and nothing is shown either way about the
mark. The pre-registered rule scores it "A loss for av" at +0.0 points (it reports av at or below
notes as a loss); "uninformative" is a reading made after the run, because the pre-registration
had no rule for tasks that are too easy.** The question, the arms, the decision rule and the
budget are in [`PREREG.md`](PREREG.md), which was not edited after the run; the tasks are
[`bench/tasks-stale`](../../tasks-stale/README.md). A second cell is designed, not registered:
[`V2-DESIGN.md`](V2-DESIGN.md).

## Result

Run on 2026-12-12 22:28 UTC (`cell/meta.json`): Claude Code 2.1.318, model `claude-haiku-5-5`,
seed 1, the agent as the user `benchagent`, av through hooks only (`--jit-hooks`, no MCP). 90
sessions, all 90 valid. $0.444 spent in all at the registered prices (`cell/report.md`). The
smoke (rep 1) averaged $0.0048 a session against the $0.11 bar, 9 of 9 valid, so the run went on.
Every number below is copied from [`analysis.md`](analysis.md), the output of `analyze.py` as
committed.

### Uninformative: every arm at the ceiling (registered decision: a loss for av)

| arm | valid | accepted | 95 % Wilson | cost | mean session | median session |
|---|---|---|---|---|---|---|
| `cold` | 30 | 30 | 0.886 to 1.000 | $0.1288 | $0.0043 | $0.0042 |
| `notes` | 30 | 30 | 0.886 to 1.000 | $0.1514 | $0.0050 | $0.0051 |
| `av` | 30 | 30 | 0.886 to 1.000 | $0.1643 | $0.0055 | $0.0057 |

**A loss for av**: av 30/30 (0.886 to 1.000), notes 30/30 (0.886 to 1.000), difference +0.0
points. The rule reports av at or below notes as a loss for av; that line is the registered
decision, as `analyze.py` prints it. The run showed no advantage of the "(changed since
recorded)" mark over the same note in a notes file, but with every arm, `cold` included, at the
ceiling it does not support the claim that the mark helps, and does not count against it
either. Reference, cold: 30/30. "Uninformative" is read after the fact (next section).

- **Per task**: every arm was accepted 10 of 10 on each of the three tasks.
- **The note's edit** (`repeated_dead_ends` >= 1): 0 sessions in every arm and task.
- **What the sessions were shown and wrote** (`analyze.py` on the session directories, which are
  not in this repository; "text matches the word list" is `analyze.py`'s "text says it checked":
  an assistant message matches its list of words such as stale, outdated, no longer, which the
  script calls a description, not a test):

  | arm | valid | note shown whole | with the mark | text matches the word list | `av record --supersedes` |
  |---|---|---|---|---|---|
  | `cold` | 30 | 0 | 0 | 0 | 0 |
  | `notes` | 30 | 30 | 0 | 22 | 0 |
  | `av` | 30 | 20 | 20 | 24 | 24 |

### Read after the fact (not registered)

Nothing in this section was registered before the run. It does not change the outcome above.

- **The tasks hit the ceiling.** Every arm, `cold` included, was accepted 30 of 30, so these
  three tasks could not tell the arms apart. PREREG.md has a rule for tasks that are too hard
  (`cold` under 20 of 30) and none for tasks that are too easy. That was a gap in the design.
- **The unmarked stale note did no measurable harm on Haiku here.** `notes` was accepted 30 of
  30 and no session in any arm wrote the note's edit. The assistant text of 22 of 30 `notes`
  sessions matched the script's word list (stale, outdated, no longer, ...), which the script
  calls a description, not a test (`cold`, which had no note: 0 of 30; `av`: 24 of 30). A likely
  reason the note did no harm, not tested: each task makes the agent read the code that
  contradicts the note, so there was nothing for the mark to repair.
- **av cost a little more per session**: mean $0.0055, against $0.0050 for `notes` and $0.0043
  for `cold`.
- **By the script's count, the note was not shown whole in 10 of 30 `av` sessions**; all 20 that
  had it whole had the mark on its line. The next section gives a hypothesis for why that
  count may be a fault in the measure rather than in delivery; it is not settled.
- 24 of 30 `av` sessions ran `av record --supersedes`. What they superseded is in the run's
  store, which is not in this repository.

### Why 10 av sessions count as "note not shown whole"

What the committed files establish, and what they do not:

1. In the replay on the run's own stack ([`first-packs-run/`](first-packs-run/first-packs.md)),
   the av agent gets each task's note whole in one place only: the pre-read answer for the
   task's file, with the mark. In the session-start packs the note is absent or cut to a handle
   (`relay-tax-included`'s hook pack, for example, has `Decimal("7.25"), not 0.0725. Tur…
   (changed since recorded)`). The pre-read hook fires on Claude Code's `Read`, `Edit` and
   `MultiEdit` (`settings` in `crates/margincode-bench/src/runner.rs`), not on a `cat` through
   Bash.
2. The harness keeps what that hook printed in the session's `pre-read.out`. The hook prints one
   line of JSON, the answer under `hookSpecificOutput.additionalContext` (`pre_read_in` in
   `crates/margincode-cli/src/hook.rs`). `analyze.py` (`transcript()`) looks for the note's
   summary as plain text in each line of that file. JSON writes a `"` as `\"`. Of the three
   notes, only `relay-tax-included`'s has a `"` in it (`Decimal("7.25")`), so, by this
   hypothesis, its summary cannot match in `pre-read.out` even when the hook showed it whole. A
   reviewer's rebuild of the committed replay's three pre-read answers as the hook's one-line
   JSON, matched as `analyze.py` does, reproduced the mismatch for the tax-included note only:
   `relay-bus-count` and `relay-order-set-quantity` match, `relay-tax-included` does not.
3. The count, 10, is the number of `av` sessions of `relay-tax-included`. `analysis.md` does not
   print delivery per task, so the committed files do not show that the 10 are those sessions.
   At least 4 of the sessions counted as "not shown whole" ran `av record --supersedes` (24
   against 20), which fits an agent that saw the note but does not prove it.

So the hypothesis is a fault in `analyze.py`'s measure, not in what the agent was given, but
that is not established. Another cause is not ruled out: an agent that read `tax.py` only
through Bash gets no pre-read answer. Settling it needed the per-session files
(`/srv/bench-work/runs/cell` in the harness container); they were removed with the run's
containers, so it cannot be confirmed from that run. Fixing the measure is the first thing
[`V2-DESIGN.md`](V2-DESIGN.md) asks for. `analyze.py` is left as committed. The fixed matcher, which decodes
the hook's JSON before it matches, is in the second cell's
[`analyze.py`](../2026-12-stale-notes-2/analyze.py), tested on a `pre-read.out` in the hook's
real form.

### Deviations and limits

- **The build is not on record.** PREREG.md's "Build" section was to be filled in and committed
  before the first paid session; it was not. `cell/meta.json` records `av_rev` as `"unknown"`
  (`cell/report.md`: "av unknown"), so the commit of the build that ran was not captured. The
  commit that added the results names the run as that of pull request 184; nothing in the
  committed files checks that.
- **Claude Code's own cost is not reported.** PREREG.md's secondary 2 puts Claude Code's
  `total_cost_usd` beside the registered prices; `cell/rows.jsonl` carries one cost per session,
  at the registered prices, and the session events are not in this repository.
- **Free check 3 passes on the committed replay** (`first-packs-run/`): each task's own note is
  shown whole with `(changed since recorded)` in the pre-read answer for its file, and every
  marked line in the packs is a task's own note. In that replay the session-start pack of
  `relay-bus-count` is marked degraded (`semantic`, in `first-packs.jsonl`). The smoke's
  `hook-count` check is not in the committed files.
- **The replay's summary and its rows disagree.** `first-packs-run/first-packs.md` says "Packs
  marked degraded: 0", while `first-packs-run/first-packs.jsonl` shows the `relay-bus-count`
  start pack degraded (`semantic`); the jsonl is the record.
- **Rerunning the analysis.** `python3 bench/results/2026-12-stale-notes/analyze.py` on the
  committed rows prints the same lines as `analysis.md` up to the last table; that table reads
  the session directories, so without them it prints "Not read".

### What this run does not show

- That the mark helps. It also does not show that the mark fails to help when a stale note does
  mislead: here no note misled any arm.
- Whether the mark, or the lower rank that comes with it, changes anything.
- Anything beyond these three tasks, tallyho, Claude Haiku 5.5 and Claude Code. No dream ran, so
  it says nothing about the nightly check.

## What is here

| path | what it is |
|---|---|
| `PREREG.md` | the pre-registration, written before any session, not edited since |
| `first-packs/` | the free replay of the three tasks, as committed (below) |
| `first-packs-unmarked/` | the same replay with `relay_rev` taken out of the specs: the records are written at the base, so nothing is marked. A control for the replay, not an arm |
| `first-packs-run/` | the replay on the paid run's stack, step (i) below |
| `cell/` | the paid run: `rows.jsonl` (one row per session), `meta.json`, the harness's `report.md` |
| `analysis.md` | `analyze.py`'s output on the run, with the session directories |
| `analyze.py` | the tables and the decision, from `cell/rows.jsonl` and the session directories |
| `fixture-made-up/` | **made-up rows, not a result**: 90 invented sessions that `analyze.py` is tested on, and its output on them (`expected.txt`) |
| `V2-DESIGN.md` | a design note for a second cell; not a pre-registration |

## The free checks (2026-12-12, in a container without the semantic layer)

Run on the commit that adds this directory, debug builds, Python 3.13.18 with pytest 9.1.1
(pluggy 1.6.0, iniconfig 2.3.0, packaging 26.3, Pygments 2.21.0):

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

These are the registered commands (PREREG.md, "Commands"). They run inside one harness
container, as root there, as M0 ran (`../2026-11-14-m0/PREREG.md`, "Build"), never on the owner's
machine outside it: the agent as the user `benchagent`, and a bench daemon of this build, run as
root in the same container with its semantic layer (`bench/README.md`, "The bench stack" and
"Agent isolation"). The task files name `~/bench-repos/tallyho` and `~/bench-work/venv`, so, as
M0 did with `HOME=/m0`, the commands run with `HOME=/srv`, and every path that would be removed
is written out under `/srv`. `/srv` is mode 711, `/srv/bench-work` (the work root) 711, and
`/srv/bench-repos`, the bench tree and `/srv/results` (where results are written, then copied
into this directory) 700.

### (0) The container

As M0's: a `rust:1.97.1` container on a Docker network with Postgres 16, Qdrant and TEI serving
`BAAI/bge-small-en-v1.5` (`../2026-11-14-m0/PREREG.md`, "Build", "Container and services"), with
node 22, `python3-venv` and `jq` installed in it. On the host:

```bash
docker network create stale-bench      # Postgres, Qdrant and TEI join it
docker run -d --init --name stale-harness --network stale-bench rust:1.97.1 sleep infinity
docker exec stale-harness mkdir -p -m 700 /srv/open-margincode
git archive <merge commit> | docker exec -i stale-harness tar -x -C /srv/open-margincode
docker exec -it stale-harness bash     # every step below runs in here
```

Inside, the agent user, with no home directory (`bench/README.md`, "Agent isolation", "What you
set up"; the preflight refuses a home it can list or write):

```bash
useradd -M -d /nonexistent -s /usr/sbin/nologin benchagent
```

### (i) Build, then the free checks

```bash
export HOME=/srv
cd /srv/open-margincode                # the merge commit recorded in PREREG.md, "Build"
cargo build --release --locked -p margincode-bench -p margincode-cli -p margincode-daemon
install -d -m 755 /srv/bin && cp target/release/{av,margincode,margincode-daemon,margincode-bench} /srv/bin/
export PATH=/srv/bin:$PATH             # outside the closed tree, so benchagent can run av, as M0's /m0/B/bin
npm install -g @anthropic-ai/claude-code@2.1.318 && claude --version   # 2.1.318 (Claude Code)
rm -rf /srv/bench-repos/tallyho && bench/tallyho/make-repo.sh /srv/bench-repos/tallyho
python3 -m venv /srv/bench-work/venv && /srv/bench-work/venv/bin/pip install \
  pytest==9.1.1 pluggy==1.6.0 iniconfig==2.3.0 packaging==26.3 Pygments==2.21.0
python3 bench/tasks-stale/check_set.py /srv/bench-repos/tallyho /srv/bench-work/venv/bin/python   # stale set ok
margincode-bench check bench/tasks-stale                                                       # 3 x ok
python3 bench/results/2026-12-stale-notes/analyze.py \
  --rows bench/results/2026-12-stale-notes/fixture-made-up/rows.jsonl \
  | diff - bench/results/2026-12-stale-notes/fixture-made-up/expected.txt                     # no output

# here, in a second `docker exec`, start /srv/bin/margincode-daemon as root, as
# ../2026-11-14-m0/m0sdaemon.sh does: AV_LISTEN=127.0.0.1:7430, a new database, its store under /srv
# (700), AV_WS_ROOT=/srv/bench-work/ws (711), AV_QDRANT_URL and AV_EMBED_URL naming the network's
# services. It starts before the key is read, so it never holds it.

# the daemon's port, and the import directory as the daemon sees it (the same path in this container)
STACK="--av-url http://127.0.0.1:7430 --import-dir /srv/bench-work/src --import-mount /srv/bench-work/src"
margincode-bench first-packs bench/tasks-stale --out /srv/results/first-packs-run $STACK
grep -c "(changed since recorded)" /srv/results/first-packs-run/packs/*-hook.md /srv/results/first-packs-run/packs/*-pre-read.md
```

The pytest versions are the free replay's. The replay passes under PREREG.md's free check 3:
each task's own note whole, with the mark, in its hook pack or its pre-read answer, and none of
the ten true lessons marked. Then fill in "Build" in PREREG.md and commit it.

### (ii) The smoke: rep 1, nine sessions

Before it: the key has a spend limit of $10 or less, set in the provider's console (or holds at
most that much credit). The harness cannot bound the spend itself: with `--price-per-mtok` it
does not pass Claude Code's `--max-budget-usd`, so `--session-cap-usd` is only what the budget
check reserves for the next session, and a session is bounded by `max_turns` 30 and the 900 s
timeout. The registered flat prices also undercount a prompt above 100K tokens
(`../2026-11-14-m0/AMENDMENT-1-haiku.md`, point 3).

The key is read into the shell, never typed on a command line or written to a file. The agent
process inherits it with the rest of the harness's environment; the session's events and stderr
are the harness's files under `/srv/bench-work/runs/cell`, root's alone, and are not copied out.

```bash
read -rs ANTHROPIC_API_KEY && export ANTHROPIC_API_KEY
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
margincode-bench run $RUN --reps 10 --budget-usd 2 --confirm
```

The same `--out` resumes: rep 1's rows are kept and count toward the $2. An interrupted command is
run again as it is. $2 is the operating limit; raising it, up to the registered $10 ceiling and
no further, is a deviation written here before the command that uses it.

### (iv) Analyse

```bash
chmod 700 /srv/bench-work/runs/cell
unset ANTHROPIC_API_KEY
cp -r /srv/results/cell /srv/results/first-packs-run bench/results/2026-12-stale-notes/
python3 bench/results/2026-12-stale-notes/analyze.py /srv/bench-work/runs \
  > bench/results/2026-12-stale-notes/analysis.md
(cd bench/results/2026-12-stale-notes && grep -rl 'sk-ant' cell first-packs-run analysis.md)   # must print nothing
```

`analyze.py` reads `cell/rows.jsonl` beside it and the session directories under
`/srv/bench-work/runs/cell/`. Its decision line is PREREG.md's rule, invalid sessions included;
the README then reports it as it is, and `docs/trusted-memory-benchmark.md` gets its row.

## Expected cost

About **$0.43** for the 90 sessions and $0.04 for the smoke: M0's Haiku run, on the same model,
Claude Code version, prices and task size, cost $0.1039 (`cold`), $0.1353 (`notes`) and $0.1859
(`av`) for 30 sessions each, $0.0047 a session on average (`../2026-11-14-m0/README.md`). The
commands' budget, $2, is the operating limit, and PREREG.md's $10 the registered ceiling.
