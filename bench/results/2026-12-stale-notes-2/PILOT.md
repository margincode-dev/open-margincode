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
- **Budget**: a cap of **$2** for the whole pilot, held by the harness's `--hard-cap-usd 2`
  (step (ii); the key has no spend limit of its own); the commands' operating limit is
  `--budget-usd 1`, a soft one. Raising it up to $2, and
  no further, is a deviation written below before the command that uses it. By the first cell's
  measure ($0.444 for 90 Haiku sessions) the 70 sessions cost about $0.35.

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

- **The smoke**: rep 1 first (14 sessions). Go on only if all 14 rows are `ok` (the first
  cell's rule: a smoke session that is not `ok` stops the run), their mean cost is under
  **$0.025** a session (70 × $0.025 = $1.75, under the $2 cap; the first cell's smoke measured
  $0.0048), and `meta.json` names `2.1.318 (Claude Code)`, `benchagent`, `claude-haiku-5-5` and,
  as `av_rev`, the commit archived in (0). Otherwise the pilot stops there and the owner is
  asked. `--session-cap-usd 0.11` is another number: what the budget checks hold back for the
  next session before starting it, and, with `--hard-cap-usd`, the `--max-budget-usd` Claude
  Code is given for each session; not a bar for the mean.
- A mean between about $0.013 and $0.025 still goes on, but then the 70 sessions do not fit
  under `--budget-usd 1` (a session starts only while the spent plus $0.11 is within it), so the
  last ones are skipped for budget unless the limit is raised (a deviation, up to $2).
- **Budget**: sessions stop launching before `--budget-usd` would be exceeded (the harness's own
  check, made before each session; the one running then finishes). Sessions skipped for budget
  are reported as such; a task left with fewer than 4 valid sessions in an arm is dropped by
  rule 1.

## Commands

Inside one harness container only, never on the owner's machine outside it, with `HOME=/srv` (the
task files name `~/bench-repos/tallyho` and `~/bench-work/venv`). The steps are written out here,
not taken from the first cell's (0) and (i), because the `cold` and `notes` arms need less. Read
in the harness at the commit this file was written in:

- **No av, no daemon, no stack.** A run starts a daemon only if an arm uses av
  (`crates/margincode-bench/src/orchestrate.rs`, `run`); a `cold` or `notes` session works in a
  scrubbed git copy of the task repository (`runner.rs`, `run_session`), with no hooks
  (`settings`) and no MCP server (`mcp_config`), and the agent-user preflight asks for the `av`
  CLI and the import directory only when an arm uses av (`isolate.rs`, `preflight`). So: no
  Postgres, Qdrant or TEI, no `margincode-daemon`, `av` or `margincode` binary, no `--av-url`,
  `--av-ws-root` or `--jit-hooks`.
- **Still needed**: `margincode-bench` built at the commit run, Claude Code 2.1.318 (its
  `--version` goes into `meta.json`; the agent user must be able to run it), git, the tallyho
  repository with its `stale2` branch (`make-repo.sh`), the venv the task files name, `jq` for the
  checks below, and the agent user `benchagent` with the modes the preflight checks (it refuses a
  run while that user can enter the bench tree, the task repository or the results).
- **Checked, installed by the operator**: node 22 and npm. The `rust:1.97.1` image has neither,
  and Debian's `nodejs` package may not be 22; this repository records how an earlier cell got
  node (a nodejs.org tarball, checksum checked: `../2026-11-13-standing-and-dreams/AMENDMENT-1-stage-b.md`)
  but no command, so the install method is the operator's. Step (0) ends with the check.
- **Kept without a check here**: Python 3.13, the first cell's version in the same `rust:1.97.1`
  image, and the pytest pins, which are the free replay's.

### (0) The container

On the host, in a checkout of the commit to run (the merge of this file's change, or later):

```bash
REV=$(git rev-parse HEAD) && echo "$REV"    # the commit the pilot runs; it goes into meta.json
docker run -d --init --name stale2-pilot rust:1.97.1 sleep infinity
docker exec stale2-pilot mkdir -p -m 700 /srv/open-margincode
git archive "$REV" | docker exec -i stale2-pilot tar -x -C /srv/open-margincode
echo "$REV" | docker exec -i stale2-pilot sh -c 'umask 077 && cat > /srv/REV'
docker exec -it stale2-pilot bash          # every step below runs in here
```

Inside, install node 22 and npm (the method is the operator's; see above), then the steps below.
A line that prints `stop:` here or in (i) ends the pilot before (ii): `node --version` must print
`v22.` and `claude --version` `2.1.318`.

```bash
node --version | grep -q '^v22\.' && npm --version || echo "stop: node 22 and npm are needed"
apt-get update && apt-get install -y python3-venv jq
useradd -M -d /nonexistent -s /usr/sbin/nologin benchagent
mkdir -p /srv/bench-work /srv/bench-repos /srv/results
chmod 711 /srv /srv/bench-work                              # the work root: the agent passes through
chmod 700 /srv/open-margincode /srv/bench-repos /srv/results  # closed to the agent
export HOME=/srv REV=$(cat /srv/REV)                         # in every shell that runs a step below
```

### (i) The build, the free checks

```bash
cd /srv/open-margincode                # a `git archive` of $REV: no .git, so --av-rev passes it
cargo build --release --locked -p margincode-bench
install -d -m 755 /srv/bin && cp target/release/margincode-bench /srv/bin/
export PATH=/srv/bin:$PATH
npm install -g @anthropic-ai/claude-code@2.1.318
node --version | grep -q '^v22\.' || echo "stop: node is not 22"
claude --version | grep -q '^2\.1\.318 ' || echo "stop: Claude Code is not 2.1.318"   # 2.1.318 (Claude Code)
rm -rf /srv/bench-repos/tallyho && bench/tallyho/make-repo.sh /srv/bench-repos/tallyho
python3 -m venv /srv/bench-work/venv && /srv/bench-work/venv/bin/pip install \
  pytest==9.1.1 pluggy==1.6.0 iniconfig==2.3.0 packaging==26.3 Pygments==2.21.0
python3 bench/tasks-stale2/check_set.py /srv/bench-repos/tallyho /srv/bench-work/venv/bin/python  # stale2 set ok
margincode-bench check bench/tasks-stale2                                                       # 7 x ok
bench/results/2026-12-stale-notes-2/fixture-made-up/check.sh                                    # fixture ok
```

### (ii) The smoke: rep 1, fourteen sessions

The key has no spend limit at the provider, so the pilot's hard cap is the harness's
**`--hard-cap-usd 2`** (in `$PILOT`). It bounds the worst-case real cost of the sessions the
harness starts: no session starts once the sum so far, each session counted as the larger of
Claude Code's reported cost and the harness's estimate (a session with no result event, or one
whose reported cost is missing, not a number, zero or negative, as the whole $0.11), plus $0.11
would pass $2. Inside a session it relies on Claude Code: every session
is given `--max-budget-usd 0.11`, and the harness stops nothing that is already running, so the
real spend stays within $2 only as long as Claude Code honours that limit. `--budget-usd 1` stays
the operating limit; if the provider's console lets a spend limit be set on the key, setting it to
$2 as well is recommended, but nothing here assumes it.

`--budget-usd` alone is soft:

- without `--hard-cap-usd`, with `--price-per-mtok` the harness does not pass Claude Code's
  `--max-budget-usd` (`runner.rs`, `claude_command`), so no session is stopped at
  `--session-cap-usd`; a session is bounded only by `max_turns` 30 and the 900 s timeout of the
  task files;
- `--budget-usd` adds up the harness's own estimates, the tokens each session's events show at
  the flat `--price-per-mtok` prices (`metrics.rs`, `compute_priced`), not what the provider
  bills; those prices undercount a prompt above 100K tokens, which Anthropic bills higher
  (`../2026-11-14-m0/AMENDMENT-1-haiku.md`, point 3);
- it is checked before each session, not during one (`orchestrate.rs`, `run_sessions`).

(For `--budget-usd`, without `--price-per-mtok` a session with no result event would be charged
`--session-cap-usd`; with it, as here, such a session is charged the tokens its events show. For
`--hard-cap-usd` it counts as the whole $0.11 either way.)

The key is read into the shell, never typed on a command line, echoed or written to a file.

```bash
read -rs ANTHROPIC_API_KEY && export ANTHROPIC_API_KEY
unset ANTHROPIC_BASE_URL ANTHROPIC_AUTH_TOKEN
export ANTHROPIC_DEFAULT_HAIKU_MODEL=claude-haiku-5-5 ANTHROPIC_SMALL_FAST_MODEL=claude-haiku-5-5 \
  CLAUDE_CODE_SUBAGENT_MODEL=claude-haiku-5-5 DISABLE_AUTOUPDATER=1
PILOT="bench/tasks-stale2 --arms cold,notes --seed 1 \
  --price-per-mtok 0.10,0.125,0.01,0.50 --session-cap-usd 0.11 --hard-cap-usd 2 \
  --out /srv/results/pilot \
  --agent-user benchagent --av-rev $REV"
margincode-bench run $PILOT --reps 1 --budget-usd 1             # prints the plan, spends nothing
margincode-bench run $PILOT --reps 1 --budget-usd 1 --confirm   # 14 sessions
jq -r '.claude_version, .agent_isolation, .models[]' /srv/results/pilot/meta.json
[ "$(jq -r .av_rev /srv/results/pilot/meta.json)" = "$REV" ] && echo "av_rev is $REV"   # else stop
jq -r .status /srv/results/pilot/rows.jsonl | sort | uniq -c          # 14 ok, nothing else
jq -s 'map(.cost_usd) | add / length' /srv/results/pilot/rows.jsonl   # under 0.025 to go on
jq -r .hard_cap_usd /srv/results/pilot/meta.json                     # 2
```

`margincode-bench run --confirm` refuses an `--av-rev` that is not a commit id (7 to 40 lowercase
hex digits), so a placeholder left in `$PILOT` stops it before any session; the comparison above
is what shows the id is the commit that was archived and built.

### (iii) The other 56 sessions: reps 2 to 5

```bash
margincode-bench run $PILOT --reps 5 --budget-usd 1 --confirm
```

The same `--out` resumes: rep 1's rows are kept and count toward the budget. An interrupted
command is run again as it is. Every command uses the same `$PILOT`, so the same `--av-rev`: a
resumed run rewrites `meta.json` with its own command's values (`orchestrate.rs`,
`run_sessions`), and nothing compares its `av_rev` with the earlier one's. After it, run the
`av_rev` comparison of (ii) again.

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
`--reps`, `--seed`, `--price-per-mtok`, `--session-cap-usd`, `--hard-cap-usd`, `--out`,
`--agent-user`, `--av-rev`, `--budget-usd`, `--confirm`), and both plans were printed without
`--confirm`, with `$PILOT` as above (the uid is the machine's that printed them):

```text
$ margincode-bench run $PILOT --reps 1 --budget-usd 1
plan: 7 tasks × 2 arms × 1 reps = 14 sessions (seed 1)
model: claude-haiku-5-5
  cold: 7 sessions (below 30: no significance claim)
  notes: 7 sessions (below 30: no significance claim)
estimated cost: unknown (run a pilot or pass --est-session-usd); worst case $1.54 at the $0.11 per-session cap
budget: $1.00; sessions stop launching once spent + one session's cap would exceed it
hard cap: $2.00; every session gets claude --max-budget-usd 0.11, and sessions stop launching once the worst-case real cost so far (per session the larger of Claude Code's reported cost and the estimate, or the cap without a result) + one session's cap would exceed it
agent isolation: the agent runs as user benchagent (uid 30033); what that user can read is checked before the first session
dry run: nothing launched (pass --confirm to run)

$ margincode-bench run $PILOT --reps 5 --budget-usd 1
plan: 7 tasks × 2 arms × 5 reps = 70 sessions (seed 1)
model: claude-haiku-5-5
  cold: 35 sessions
  notes: 35 sessions
estimated cost: unknown (run a pilot or pass --est-session-usd); worst case $7.70 at the $0.11 per-session cap
budget: $1.00; sessions stop launching once spent + one session's cap would exceed it
hard cap: $2.00; every session gets claude --max-budget-usd 0.11, and sessions stop launching once the worst-case real cost so far (per session the larger of Claude Code's reported cost and the estimate, or the cap without a result) + one session's cap would exceed it
agent isolation: the agent runs as user benchagent (uid 30033); what that user can read is checked before the first session
dry run: nothing launched (pass --confirm to run)
```

A `--budget-usd` above 2 is refused at start-up with `--hard-cap-usd 2` (`--budget-usd 3.00 is
above --hard-cap-usd 2.00`), so raising the operating limit past the cap needs the cap raised in
the same command, which is a deviation. No flag had to be added for arms or reps; `--av-rev` was
added in the same change as this file, and limited to a commit id after a review, before any
session; `--hard-cap-usd` was added after it, before any session, because the key has no spend
limit of its own.

---

## Deviations

Written on 2026-12-13, after the pilot's 70 sessions (all `ok`; the result is in
[`README.md`](README.md), "Pilot result"). No deviation touched the sessions, the arms, the
budget, the rule or the analysis. The plan above the line is the text as committed before the
pilot, unchanged; the changes are recorded here only.

1. **The decision's file name.** Step (iv) wrote `analyze.py --pilot` to `pilot.md`. On a
   case-insensitive file system (Windows, macOS) that is the same path as this file, so the
   operator's command overwrote `PILOT.md` with the decision. `PILOT.md` was restored from git
   (this file, as committed before the pilot) and the decision was saved as
   [`pilot-decision.md`](pilot-decision.md), `analyze.py --pilot`'s output unchanged. Step (iv)
   is read as writing `pilot-decision.md`, and "`pilot.md` is the decision" as
   "`pilot-decision.md` is the decision". Its two commands, as changed, are:

   ```bash
   python3 bench/results/2026-12-stale-notes-2/analyze.py --pilot > bench/results/2026-12-stale-notes-2/pilot-decision.md
   (cd bench/results/2026-12-stale-notes-2 && grep -rl 'sk-ant' pilot pilot-decision.md)   # must print nothing
   ```

   The session archive (`pilot-sessions.tgz`) is kept outside the repository, as step (iv) says.
2. **A version check that stops (proposed for any rerun).** The checks of (0) and (i) only print
   `stop:`; nothing halts a step that follows. For any rerun, step (ii) should begin, before the
   key is read, with this line:

   ```bash
   node --version | grep -q '^v22\.' && claude --version | grep -q '^2\.1\.318 ' \
     || { echo "stop: node 22 and Claude Code 2.1.318 are needed"; exit 1; }
   ```

   Run it on its own line: in the interactive shell of (0) a failure closes that shell and
   returns to the host, which is the stop (do not go on, and re-export (0)'s variables if the
   shell is entered again); in a script it ends the script. Without `exit` it would only print,
   as the checks of (0) and (i) do. The pilot itself ran on those versions (`pilot/meta.json`:
   `2.1.318 (Claude Code)`); the line was not part of the pilot's step (ii).
