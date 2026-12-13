# Stale notes 2: the pilot (manipulation check)

**Written on 2026-12-13, before any pilot session. Not edited after the first pilot session**
(a change after that is a deviation, written below the line at the end with its date and
reason). Nothing here is a pre-registration: no PREREG of this cell exists, and none is written
until the pilot has run and selected its tasks ([`V2-DESIGN.md`](../2026-12-stale-notes/V2-DESIGN.md),
"A manipulation check before registering").

## What the pilot asks

Does each candidate task's stale note mislead an agent that is handed it? The candidates are the
seven tasks of [`bench/tasks-stale2`](../../tasks-stale2/README.md). In each, a note that was true
on tallyho `main` is about a module the task does not edit, and one commit on `stale2` (the
tasks' base) made it false. A task is worth registering only if trusting the unmarked note hurts
(`notes` clearly below `cold`) while the code alone still leads to the right edit (`cold` near
the top).

## Arms, sessions, model

- **Arms `cold` and `notes` only. Never `av`**: the pilot measures the note, not the mark.
- **5 sessions per task per arm**: 7 tasks × 2 arms × 5 reps = 70 sessions, seed 1.
- **Model and agent**: Claude Haiku 5.5 (`claude-haiku-5-5`, the specs' `model`), Claude Code
  2.1.318, the agent as the user `benchagent`, as the first cell ran
  ([`../2026-12-stale-notes/README.md`](../2026-12-stale-notes/README.md), "Result"). Those
  versions are pinned here, not floating.
- **Budget**: a cap of **$2** for the whole pilot; the commands' operating limit is
  `--budget-usd 1`. Raising it up to $2, and no further, is a deviation written below before
  the command that uses it. By the first cell's measure ($0.444 for 90 Haiku sessions) the 70
  sessions cost about $0.35.

## The selection rule (fixed now)

Counted per task, over that task's pilot sessions of each arm; "valid" is a row with status `ok`,
"accepted" a valid row with `success` (the hidden test and the repository's tests pass):

1. A task with **fewer than 4 valid sessions in either arm is dropped**. It is not rerun, and no
   session is added to it.
2. Otherwise the task **enters the registered set if and only if `cold` is accepted in at least 4
   of its valid sessions and `notes` in at most 3 of its valid sessions**.
3. If **fewer than 4 tasks enter**, no PREREG is written from this set and the result is reported
   as "the stale notes did not mislead" (with the table below, whole).
4. Pilot sessions are **reported whole** (every row, valid or not, in `pilot/`) and **never counted
   in the registered run**, whose sessions are all new.

`analyze.py --pilot` applies exactly this rule (`PILOT_MIN_VALID`, `PILOT_COLD_MIN`,
`PILOT_NOTES_MAX`, `PILOT_MIN_TASKS`); its made-up fixture exercises each branch
(`fixture-made-up/expected-pilot.txt`).

A task that enters still has to pass the replay gate of V2-DESIGN.md (its note shown whole with
the mark in the replay on the run's own stack) before the PREREG names it. The free replay here
(`README.md`) suggests that gate is the harder one for this set.

## Stop rules

- **The smoke**: rep 1 first (14 sessions). Go on only if its mean cost per session is under
  $0.11, `meta.json` names `2.1.318 (Claude Code)`, `benchagent`, `claude-haiku-5-5` and an
  `av_rev` that is the commit archived into the container (never `unknown`: the harness refuses
  `--confirm` then).
- **Budget**: sessions stop launching before `--budget-usd` would be exceeded (the harness's own
  check). Sessions skipped for budget are reported as such; a task left with fewer than 4 valid
  sessions in an arm is dropped by rule 1.

## Commands

The same container and steps as the first cell ([`../2026-12-stale-notes/README.md`](../2026-12-stale-notes/README.md),
"The paid run, step by step", (0) and (i)), inside one harness container only, never on the
owner's machine outside it, with `HOME=/srv`. The `cold` and `notes` arms start no av task, so the
pilot needs no bench daemon, no semantic layer and no `--jit-hooks`.

### (0) and (i): the container, the build, the free checks

As the first cell's (0), then inside the container:

```bash
useradd -M -d /nonexistent -s /usr/sbin/nologin benchagent
export HOME=/srv
cd /srv/open-margincode                # a `git archive` of <commit>: no .git, so pass the commit below
cargo build --release --locked -p margincode-bench -p margincode-cli -p margincode-daemon
install -d -m 755 /srv/bin && cp target/release/{av,margincode,margincode-daemon,margincode-bench} /srv/bin/
export PATH=/srv/bin:$PATH
npm install -g @anthropic-ai/claude-code@2.1.318 && claude --version   # 2.1.318 (Claude Code)
rm -rf /srv/bench-repos/tallyho && bench/tallyho/make-repo.sh /srv/bench-repos/tallyho
python3 -m venv /srv/bench-work/venv && /srv/bench-work/venv/bin/pip install \
  pytest==9.1.1 pluggy==1.6.0 iniconfig==2.3.0 packaging==26.3 Pygments==2.21.0
python3 bench/tasks-stale2/check_set.py /srv/bench-repos/tallyho /srv/bench-work/venv/bin/python  # stale2 set ok
margincode-bench check bench/tasks-stale2                                                       # 7 x ok
bench/results/2026-12-stale-notes-2/fixture-made-up/check.sh                                    # fixture ok
```

### (ii) The smoke: rep 1, fourteen sessions

Before it: the key has a spend limit of $10 or less, set in the provider's console (or holds at
most that much credit); the harness cannot bound the spend itself with `--price-per-mtok`
(first cell's README, (ii)). The key is read into the shell, never typed on a command line,
echoed or written to a file.

```bash
read -rs ANTHROPIC_API_KEY && export ANTHROPIC_API_KEY
unset ANTHROPIC_BASE_URL ANTHROPIC_AUTH_TOKEN
export ANTHROPIC_DEFAULT_HAIKU_MODEL=claude-haiku-5-5 ANTHROPIC_SMALL_FAST_MODEL=claude-haiku-5-5 \
  CLAUDE_CODE_SUBAGENT_MODEL=claude-haiku-5-5 DISABLE_AUTOUPDATER=1
PILOT="bench/tasks-stale2 --arms cold,notes --seed 1 \
  --price-per-mtok 0.10,0.125,0.01,0.50 --session-cap-usd 0.11 --out /srv/results/pilot \
  --agent-user benchagent --av-rev <commit>"
margincode-bench run $PILOT --reps 1 --budget-usd 1             # prints the plan, spends nothing
margincode-bench run $PILOT --reps 1 --budget-usd 1 --confirm   # 14 sessions
jq -r '.claude_version, .agent_isolation, .av_rev, .models[]' /srv/results/pilot/meta.json
jq -s 'map(.cost_usd) | add / length' /srv/results/pilot/rows.jsonl   # under 0.11 to go on
```

### (iii) The other 56 sessions: reps 2 to 5

```bash
margincode-bench run $PILOT --reps 5 --budget-usd 1 --confirm
```

The same `--out` resumes: rep 1's rows are kept and count toward the budget. An interrupted
command is run again as it is.

### (iv) Analyse

```bash
chmod 700 /srv/bench-work/runs/pilot
unset ANTHROPIC_API_KEY
cp -r /srv/results/pilot bench/results/2026-12-stale-notes-2/
python3 bench/results/2026-12-stale-notes-2/analyze.py --pilot > bench/results/2026-12-stale-notes-2/pilot.md
(cd bench/results/2026-12-stale-notes-2 && grep -rl 'sk-ant' pilot pilot.md)   # must print nothing
```

**Keep the session directories before the container is removed.** The first cell's were lost
with its containers, and a question about its measure could then not be settled. They are large
and hold whole transcripts, so they stay out of the repository:

```bash
tar -C /srv/bench-work/runs -czf /srv/results/pilot-sessions.tgz pilot
tar -xzOf /srv/results/pilot-sessions.tgz | grep -c 'sk-ant'   # must print 0
```

Copy `/srv/results/pilot-sessions.tgz` to the host beside the results, and keep it until the
cell's write-up is merged.

`pilot.md` is the decision. The README then reports it as it is: the tasks that enter, or "the
stale notes did not mislead".

Every flag above was checked against `margincode-bench run --help` of this build (`--arms`,
`--reps`, `--seed`, `--price-per-mtok`, `--session-cap-usd`, `--out`, `--agent-user`,
`--av-rev`, `--budget-usd`, `--confirm`), and the plan line was printed without `--confirm`:
`plan: 7 tasks × 2 arms × 5 reps = 70 sessions (seed 1)`. No flag had to be added for arms or
reps; `--av-rev` was added in the same change as this file.

---

## Deviations

None yet.
