# margincode-bench: running the benchmark

> **The task set is not included.** The ten tasks this guide was written for come from a private
> repository, so `bench/tasks/` is left out of the public repo. The harness works with any task
> specs in the same format (see `crates/margincode-bench/src/spec.rs`); a minimal one:
>
> ```toml
> name = "my-task"
> repo_path = "~/projects/my-repo"   # a local git repo
> base_rev = "abc1234^"              # where the agent starts
> fix_rev = "abc1234"                # a known-good solution, for checking the tests
> goal = "What the agent should do, in a paragraph."
> relevant_files = ["src/app.py"]
> verify_cmd = "python -m pytest -q tests/test_my_task.py"
> verify_timeout_secs = 300
> max_turns = 40
> ```


> Two public task sets ship instead, each with a script that builds its repo
> ([Public task sets](#public-task-sets)): `bench/tasks-tallyho` (a small Python shop library)
> and `bench/tasks-scholion` (this repository with injected bugs).

The runs about memory you can trust (wrong notes, reverted work, irrelevant notes, dreams) are
summed up, with links to each result, in
[`docs/trusted-memory-benchmark.md`](../docs/trusted-memory-benchmark.md).

The guards against hostile records (the write screen, hidden-character removal, the pack's
structure mark) are measured against a fixed corpus in [`injection/`](injection/README.md):
plain `cargo test`, no model and no money.

Plan 4 (`docs/superpowers/plans/2026-10-18-agentvcs-plan-4-benchmark.md`). Ten real tasks from
a private Python repository (below, "the bench repo") run with headless Claude Code in three arms that start from the same scrubbed
single-commit tree:

| arm | what the agent gets |
|---|---|
| `baseline` | a git checkout (one commit, no history) and nothing else |
| `av_no_packs` | an av task workspace, av hooks and the `av` CLI (the av MCP tools only with `--av-mcp`), but every pack is just the Task section |
| `av` | the same with full context packs |

The report leads with **cost and wall time per accepted task** (accepted = the task's hidden tests
pass after the session), and splits the change into engine (`baseline → av_no_packs`) and
context compiler (`av_no_packs → av`).

**Only `margincode-bench run --confirm` spends money.** Without `--confirm` it prints the plan and exits.
`--budget-usd` is required, and sessions stop launching once the money spent so far plus one
session's cap (`--session-cap-usd`, default $2.00, enforced by `claude --max-budget-usd`) would
exceed it.

`--budget-usd` adds up the harness's own costs: Claude Code's `total_cost_usd`, or, with
`--price-per-mtok`, an estimate from the tokens the events show at those flat prices; with
`--price-per-mtok`, `claude --max-budget-usd` is not passed (Claude Code's own figure is at
Claude's prices). `--hard-cap-usd N` (off by default) adds a limit on the worst-case real cost,
for a key with no spend limit of its own:

- every claude session gets `--max-budget-usd` at `--session-cap-usd`, with or without
  `--price-per-mtok`;
- each finished session counts as the larger of Claude Code's reported cost and the estimate; a
  session with no result event (killed, timed out, crashed), one whose `total_cost_usd` is
  missing, not a number, zero or negative, and a kept row from before the harness recorded
  Claude Code's figure (`claude_cost_usd`), counts as at least `--session-cap-usd`; on a resume
  the sum is rebuilt from the kept rows by the same rule;
- no session starts once that sum plus one session's cap would exceed `N`: it is recorded as
  `skipped_budget` with a reason that starts `hard cap`, the run says so in one line (how many
  sessions were not started, and the worst-case sum) and exits 2, as a budget skip does;
- `run` refuses an `N` below `--session-cap-usd`, a `--budget-usd` above `N`, and `--vendor
  grok` (no per-session limit); `meta.json` records `hard_cap_usd`, and the plan shows it.

The harness stops launching sessions; it relies on Claude Code's own per-session limit inside a
session. So the real spend stays within `N` as long as Claude Code honours `--max-budget-usd`.

## Tonight, step by step

### 0. Build

```bash
cd margincode && git pull
cargo build --release -p margincode-bench -p margincode-cli
export PATH=$PWD/target/release:$PATH        # margincode-bench and av (the hooks run `av`)
```

### 1. A Python env for the bench repo's tests

`setup_cmd` and `verify_cmd` run with the PATH you start `margincode-bench` with. The agent (`claude`)
gets the same PATH plus any directories a task lists in `path_prepend` (put first, `~/` expanded;
`check` warns about one that is missing); `path_prepend` does not apply to `setup_cmd` or
`verify_cmd`. The tallyho and relay tasks use `~/bench-work/venv/bin` there so the agent can run
pytest. Either put a venv on the PATH yourself or activate one that can run the bench repo's unit tests
at every task's base commit, because `verify_cmd` needs it too:

```bash
python3 -m venv ~/bench-work/venv && . ~/bench-work/venv/bin/activate
pip install -r <bench repo>/requirements.txt pytest   # whatever its tests need at every base commit
```

### 2. The bench stack (never your real one)

A separate compose project with its own volumes, ports and folders, and **with the semantic
layer on**: av arms refuse to start against a daemon without one (`--allow-no-semantic`
overrides), and each av session waits until its repo's embeddings are in Qdrant.

```bash
export UID GID=$(id -g)
export AV_DAEMON_PORT=7430 AV_PG_PORT=5433 AV_QDRANT_PORT=6343 AV_QDRANT_GRPC_PORT=6344 AV_TEI_PORT=8081
export AV_WS_ROOT=~/bench-work/ws AV_IMPORT_ROOT=~/bench-work/src
mkdir -p ~/bench-work/ws ~/bench-work/src
docker compose -p margincode-bench -f deploy/docker-compose.yml up -d --build
curl -s http://127.0.0.1:7430/healthz        # ok
```

Docker Desktop without WSL integration cannot mount WSL paths (README, "Docker Desktop without
WSL integration"). Then put **all** of bench-work on the Windows drive, the baseline copies
included, so every arm works on the same filesystem (`/mnt/c` is slower, and wall time is a
headline metric):

```bash
export AV_WS_ROOT=/mnt/c/Users/<you>/bench-work/ws   AV_WS_MOUNT='C:\Users\<you>\bench-work\ws'
export AV_IMPORT_ROOT=/mnt/c/Users/<you>/bench-work/src AV_IMPORT_MOUNT='C:\Users\<you>\bench-work\src'
BENCH="--work-root /mnt/c/Users/<you>/bench-work --import-dir /mnt/c/Users/<you>/bench-work/src"
```

If the stack has `AV_TOKEN` set, export the same `AV_TOKEN` for margincode-bench.

### 3. Check the tasks

```bash
margincode-bench check bench/tasks                  # every task: ok
```

Each task file's `repo_path` names the bench repo's checkout; `--repos DIR` (or `AV_BENCH_REPOS`)
replaces its parent, so a spec with `repo_path = "~/projects/<name>"` uses `DIR/<name>` instead.

### 4. Pilot (6 sessions, about $5 at most)

```bash
COMMON="--av-url http://127.0.0.1:7430 --session-cap-usd 2 $BENCH"
margincode-bench run bench/tasks --only TASK_A,TASK_B --reps 1 \
  --budget-usd 5 --out bench/results/pilot $COMMON              # prints the plan, spends nothing
margincode-bench run bench/tasks --only TASK_A,TASK_B --reps 1 \
  --budget-usd 5 --out bench/results/pilot $COMMON --confirm
```

Look at `bench/results/pilot/report.md` and at one session directory per arm under
`~/bench-work/runs/pilot/`: `events.jsonl` (the transcript), `claude.stderr`, `verify.log`,
`hook-count` (av arms; empty = invalid run), `pack.md`.

### 5. The full run

```bash
margincode-bench run bench/tasks --reps 3 --budget-usd 100 --out bench/results/$(date +%F) \
  --pilot bench/results/pilot $COMMON            # plan + estimate from the pilot's medians
margincode-bench run bench/tasks --reps 3 --budget-usd 100 --out bench/results/$(date +%F) \
  --pilot bench/results/pilot $COMMON --confirm
```

10 tasks × 3 arms × 3 reps = 90 sessions; the report says no significance is claimed below 30
valid sessions per arm. The order is rep by rep, task by task, with the arms shuffled per task
(`--seed`; each run's seed is in its `meta.json`). Interrupted? Run the same command again: finished sessions in `rows.jsonl` are kept
and count toward the budget, sessions skipped for budget are retried. `margincode-bench report DIR`
re-renders `report.md`.

`meta.json` records the commit the harness was built from (`av_rev`): `--av-rev <commit>` (or
`AV_BENCH_REV`) when given, else `git rev-parse` in the source tree the binary was built in. A tree
without `.git` (a `git archive` copied into a container, as the stale-notes run had) gives
`unknown`. `run --confirm` starts only when the value is a commit id (7 to 40 lowercase hex
digits), so `unknown` or a placeholder left in a command is refused; pass the commit you archived.
A resumed run rewrites `meta.json` with its own value, so pass the same one every time.

Commit `bench/results/<date>/` (`rows.jsonl`, `meta.json`, `report.md`); the transcripts stay in
`~/bench-work/runs`.

### 6. Token-factor calibration (optional, cents)

```bash
margincode-bench calibrate --packs ~/bench-work/runs --budget-usd 1 $BENCH              # plan
margincode-bench calibrate --packs ~/bench-work/runs --budget-usd 1 $BENCH --confirm    # one probe per pack
```

It prints the recommended `AV_TOKEN_FACTOR_CLAUDE`; set it on the bench daemon and restart it.

## How a session runs

1. **Source**: `git clone --no-hardlinks --no-tags` of the repo, checkout of `base_rev`, collapsed
   to one orphan commit with every other ref, the remote, the reflog and unreachable objects
   removed. A source cloned with `--shared` or `--reference` (`objects/info/alternates`) is
   made self-contained first (`git repack -a -d`, then the alternates file goes), or the copy
   would still read every later commit through it. Neither arm can read the real fix or
   earlier approaches from history.
2. **av arms**: that copy goes to the import folder, is registered with the bench daemon as its
   own repo (`b<run>-<task>-<arm>-<rep>`), and a task is started (`pack_mode: task_only` for
   `av_no_packs`). The workspace is checked byte for byte against `base_rev`, the task's
   `[[dead_end]]`s are recorded as `attempt` records, `.av-task` is written, and the runner waits
   for the embeddings. A relay pool's notes are the records of an earlier open task. With a
   spec's `relay_rev` (`bench/tasks-stale`), that task writes them with its workspace at that
   revision, checkpointed, and is then put back to the base tree: the records' anchors are hashed
   at `relay_rev`, so a pack at the base marks a note whose code changed since `(changed since
   recorded)`. The git arms do not use `relay_rev`. With
   `--wrong-reverted`, the pool's `no_commit` notes are the records of a second earlier task
   instead. That task merges one file (`AV_BENCH_REVERTED.md`) and has its merge reverted
   before the agent's task starts, so those records' standing is `reverted` and trunk is the
   base tree again. With `--dreamed FILE` (a file `dream-freeze` wrote, below), the store then
   gets that file's verdicts and reviews for the task, still before the agent's task starts,
   so its first pack already reads them.
3. **Claude Code**: `claude -p "<goal>" --output-format stream-json --verbose` with an empty
   `CLAUDE_CONFIG_DIR` (your `~/.claude/.credentials.json` copied in), `--setting-sources project`,
   `--settings` and `--strict-mcp-config --mcp-config` files kept outside the workspace (empty for
   the baseline; the av hooks otherwise, plus the av MCP server with `X-Av-Task` only if you pass
   `--av-mcp` (the default is hooks and CLI alone, as in the shipped Claude Code integration), and `--hook-code
   full|signatures` is passed to the session-start hook as `--code`; each `--hook-arg=X`, e.g.
   `--hook-arg=--no-map --hook-arg=--max-code=3`, is passed to it as well and named in the
   report header),
   `--permission-mode acceptEdits`, `--allowedTools Read,Edit,Write,MultiEdit,Glob,Grep,LS,Bash`
   (plus `mcp__av` in the av arms with `--av-mcp`), `--no-session-persistence`, `--max-budget-usd`, and a timeout
   that kills the whole process group (`session_timeout_secs`, default 30 min). The goal text is
   the same in every arm.
4. **Verify**: av arms checkpoint, and a run whose hooks never fired is `invalid`. Then the
   task's hidden tests are copied in (`hidden_tests` from the real fix, `local_tests` written for
   the benchmark), overwriting whatever the agent left at those paths, and `verify_cmd` runs with
   `verify_timeout_secs`. Exit 0 = accepted.
5. **Clean up**: a valid session's copy is removed once verify has run: the git arms' `ws`, and
   for the av arms the copy in the import folder, whose task is then abandoned so the bench
   daemon reclaims its workspace after `AV_WS_RETAIN_SECS`. Logs, `events.jsonl`, `pack.md` and
   `outcome.json` stay. An `invalid` session keeps everything for debugging, and `--keep-work`
   keeps every copy.

Bash is allowed, so agents can run tests; it runs inside the throwaway copies under bench-work.
Nothing but file permissions keeps it there: see the next section before a run whose numbers
matter.

## A dreamed memory (`dream-freeze`, `run --dreamed`)

Plan 16's M2 stage B compares an agent that reads the raw records with one that reads them after
a dream: `av dream` proposes verdicts on records, `av dream --verify` (another agent) agrees or
not, and an agreed verdict changes what packs show. A dream costs money and varies from run to
run, so the dreamed arm gets **one** dream, frozen, in every session:

```bash
# once: seed each task's store as a session would, dream on it twice, keep what that ended with
margincode-bench dream-freeze bench/tasks-relay-wrong --wrong-reverted \
  --dream-cmd 'claude -p "Read DREAM.md and do what it says"' \
  --verify-cmd 'claude -p "Read DREAM.md and do what it says"' \
  --out bench/results/<dir>/dreamed.json <the stack's options>
# then the arm: every av session's store gets those verdicts before its agent starts
margincode-bench run bench/tasks-relay-wrong --wrong-reverted --dreamed bench/results/<dir>/dreamed.json ...
```

`dream-freeze` runs the real `av dream` (`--av-bin`) as `--dreamer` and then `av dream --verify` as
`--verifier`, each command with `sh -c` in its run's directory beside `DREAM.md` (`--limit`,
`--timeout`, `--fix-rounds` are `av dream`'s), keeps the runs' directories under
`<work-root>/df<pid>/<task>/dreams/`, and prints stage A's tally per task: wrong notes ended
`disputed` and effective, and true lessons ended `disputed` or `outdated`, each counted once by
the note's newest effective verdict, and how many of each any verdict judged at all (a lesson no
run was handed cannot be disputed), and the records any review run was handed beside how many
of them no run gave a verdict (`handed`, `undecided`: the agent left them out because it could
not tell; read from the runs' `bundle.json`; the plan's undecided share is their ratio).
`--rounds N` makes the review run and then the verify run
N times (default 1, stage B's one verified pass). Rounds do not promise every record a look: a
judged record stays on the worklist, losing the point for never having had a verdict and, once a
verdict on it is effective, the 3 for reverted work, so wrong notes from reverted work whose
verdict was rejected, at +3, still take a place in every round. Stage A's pass is therefore
`--until-empty`: review runs back to back, with no verify run between them, so that each is
handed records no run has judged yet (a record with a proposed verdict is on no review run's
list), until one finds the worklist empty or is handed nothing an earlier run was not (only
what the agent left undecided); then verify runs until none waits for a review or one reviews
nothing. `--max-runs` (default 20) caps each pass. The file records the runs made
(`review_runs`, `verify_runs`), and the command exits 1, after writing the file, when a wrong
note or a true lesson was never handed to a run (`handed_wrong`, `handed_true`); one that was
handed and left out is undecided, which is reported. The daemon hands a record a finished run
declined only after the records that are not waiting (unless its score rose since), so the
loop reaches every record whatever the agent leaves out. It spends what the commands spend and nothing else. `--noise` and `--noise-seed` must be the run's: a session
refuses a file frozen from another pool.

The file names what stays the same from one seed to the next: a pool note by its place in the
pool, any other record (the revert's note) by its earlier task's role, kind and place, an event
by its kind, task role and place, and a quote's commit not at all when it was the run's own (a
quote without one is checked at the run's commit). A session replays it through the daemon's own
dream routes (review runs propose, verify runs review, as many runs as it takes to be handed
every record; a record's verdicts in waves, as the rounds made them, each wave proposed and
reviewed before the next, since a record with a proposed verdict is on no review run's list), so every quote is checked again in that session's store, and then checks that
every verdict ended in the state it was frozen in; anything else stops the session with an
error. `meta.json` says which memory a run's av arms started from (`memory`: `raw`,
`wrong-reverted`, `dreamed sha256:…`), the report prints it when it is not `raw`, and a results
directory holds one. Whether the daemon served plain records (`AV_PLAIN_RECORDS`: no correction
lines, no origin standing) is asked of the daemon itself and written as `plain_records`; the
report says `plain records` when it was on, and a results directory holds one setting.

## Agent isolation (`run --agent-user NAME`)

Without this option the agent runs as the user that runs the harness, and can read whatever
that user can. In one paid cell, with everything running as root in a container, 8 of 90
sessions read their task's hidden grading test from outside their working copy: from an earlier
session's kept copy (`--keep-work`), from an earlier `av` session's workspace (the daemon keeps
it for `AV_WS_RETAIN_SECS`, with the hidden test verify copied into it), and from the bench tree
itself (`bench/tasks-relay/files/`, `reference/`).

`--agent-user NAME` (Unix; the harness must run as root) starts the agent CLI as the user
`NAME`, with no supplementary groups. Per session that user gets:

- its working copy (the git arms' `ws`; in the av arms the daemon's workspace and the task's
  scratch directory), its Claude config dir, and a home of its own (`<session>/home`, also
  `TMPDIR`). They are the user's for the session and closed to everyone else;
- read access to the session's `settings.json` and `mcp.json`, and passage (no listing) through
  the directories above them.

Everything else the harness writes is root's alone: `events.jsonl`, the stderr file,
`setup.log`, `pack.md`, `verify.log`, `outcome.json`, the import dir, and the results: a `--out`
directory the harness makes is mode 700, and `rows.jsonl`, `meta.json` and `report.md` are mode
600 wherever they are written. When the agent exits, and
before the checkpoint, the hidden tests and verify, the harness kills every process of that
user and takes the working copy back (root's, no permission left for group or other, the
session directory and the daemon's directory of that repo closed). One user serves every
session, so this is what keeps session N from reading session N−1, with or without
`--keep-work`. The hidden tests are then written as new files: a symlink the agent left on the
way is removed, not followed, and so is a file at the test's own path, which may be a hard link
to one the agent kept elsewhere. The hooks write in the agent's home (their count, and with
`--jit-hooks` what the pre-read hook told the agent); the harness copies both to
`<session>/hook-count` and `<session>/pre-read.out` afterwards, as files of its own. The agent
could write to them during the session, so they are its account, not the harness's. `setup_cmd` and `verify_cmd` run as before, as the
harness's user.

**Preflight.** Before the first session, with no model, the harness tries as that user: each
task directory (enter, list), each hidden test source and relay pool (read), each source repo
(enter), the import dir (enter), the runs root and the run's directory (list), every other
entry in them (enter), and the daemon's workspace root (list) and every entry in it (enter). If
one works it refuses to run and prints the paths. It also looks in the temp directories
(`$TMPDIR`, `/tmp`, `/var/tmp`, `/dev/shm`; six levels deep, 200,000 entries at most) for files
with the same bytes as a hidden test or a local test source, and refuses when that user can
read one: a copy someone made while looking into a run is a leak like any other. It finds exact
copies only, and prints a line when it stopped at the entry limit. It also checks what a
session needs: the run directory, the agent CLI, `av`, and each `path_prepend` directory.

The run's directory, `<work-root>/runs/<run id>`, is open for passage (mode 711) only while the
run goes: when the run ends, or stops on an error, the harness sets it to 700, and a resumed run
opens it again for its own sessions. A run that is killed or panics leaves it open; the next
preflight then refuses and names the fix. A preflight that refuses removes the directories it
made (the run's directory, `--out`, the work root; only while empty, and only while each is
still the directory it made), closes one it cannot remove (mode 700), gives those that were
there their modes back, and names in the refusal what it could not put back: a mode, a
directory it closed instead of removing (the directories it made on the way to that one stay
and are not named apart), and a path it could not look at after it may have made it. Another run's directory that is still open is refused with the `chmod 700`
that closes it; the harness does not close it itself, since that run may still be going.

Results are checked too, because they hold what a `cold` or `baseline` session must not see:
`first-packs --out DIR` writes packs with the tasks' lessons to `DIR/packs/`, and `run --out`
the rows of earlier sessions. A `--out` that does not exist is made root's alone. One that
exists is tried (enter, list, and each entry in it: read a file, enter a directory) and the run
is refused if one works: `chmod 700` it. The harness also looks beside `--out`, three levels
down from its parent (20,000 entries at most, with a line when it stopped there), for other
results directories, known by a `rows.jsonl` or a `first-packs.jsonl`, and refuses when that
user can enter one. Results anywhere else it does not look for.

Last, that user's own home. The harness gives each session a `HOME` of its own, but a program
can ask the password database instead (`getpwuid`). The preflight reads the home from it
(`getent passwd NAME`, else `/etc/passwd`) and refuses to run when that directory exists and
the user can write to it (a session could leave its work there for a later one), owns it (the
owner can open it again, whatever its mode) or can list it. A home that does not exist passes:
`nobody` on Debian has `/nonexistent`.

What you set up:

- **A dedicated user.** Its processes are killed after every session, all of them, so use a
  user nothing else runs as, and one run at a time per user. Give it no home directory
  (`useradd -M -d /nonexistent NAME`), or one that is root's and `chmod 700`.
- **Results that user cannot enter.** Keep every `--out`, of `run` and of `first-packs`, under
  a directory closed to that user (`chmod 700`), such as the bench tree's `bench/results`.
  `first-packs` starts no agent and writes with default modes, and the preflight of a later
  run finds its output only beside that run's own `--out`.
- **A work root that user can reach.** Not under `/root` or another home that is closed to
  other users: the harness says so and stops, and does not move or change the one you have.
  The Python env the tasks name in `path_prepend` and `verify_cmd` (`~/bench-work/venv`) must
  be reachable too.
- **A bench tree, source repos and older runs that user cannot enter.** `chmod 700` on the top
  directory is enough (root still reads it); in a container, on the mount point of the bench
  tree.
- **For the av arms: a bench daemon that runs as root** (the harness lends its workspace to the
  agent user, and the daemon must still snapshot it), its workspace root `chmod 711`, and
  `--av-ws-root DIR` (or `AV_WS_ROOT`) so the preflight can look at it. Workspaces it kept from
  earlier runs must be closed (`chmod 700 <root>/*`) or reclaimed (`av gc`).

`meta.json` (`agent_isolation`) and the report header say `none` or the user's name, and a
results directory holds one setting. Results from before the option have no value and read as
`none`.

**What stays open.** The option closes file-system routes only. Name these with any result:

- **The daemon.** One process with at most one shared token: any session can ask it about any
  repository, an earlier session's included (its records, its diff). Closing it takes a daemon
  or a token per session.
- **The network.** The repository the tasks come from may be public, and nothing limits the
  container's egress to the model's API.
- **Directories every user can write** (`/tmp`, `/dev/shm`, a shared `CARGO_HOME`). One user
  serves all sessions, so a session can leave its own work there for a later one. The harness
  puts no grading file there, and the preflight refuses an exact copy it finds in the temp
  directories; an edited copy, or one somewhere else, it does not find. The same goes for any
  other directory that user can write to. Of those the preflight checks one, the user's home in
  the password database, and only when it exists: a home that is missing under a directory the
  user can write to can be made by a session.
- **Results outside the preflight's reach.** It checks this run's `--out` and the results
  directories beside it. Packs or rows written elsewhere (another `first-packs --out`, a copy
  of a results directory, a `--pilot` directory somewhere else) are yours to keep closed.
- **Vendors other than Claude Code.** `--vendor grok` keeps its login in the harness user's
  home, which the agent user cannot read; the option is untested with it.
- **`verify_cmd` runs what the agent wrote, as the harness's user.** A session that plants code
  the tests import runs it as root at verify time. (`replay --check` runs as the agent user.)
- The agent inherits the harness's environment (API keys, `AV_TOKEN`), as before.

## Replay your own history (`replay-tasks`, `replay`, `replay-report`)

"Would the new model, or another agent, do our work as well, and what would it cost?" Replay
answers it on your own repository: it takes N small past commits, gives the agent the tree as it
was just before each one and the commit's message as the goal, and scores what the agent did
against what the team merged. It runs on your machine with your key; only `replay --confirm`
spends money.

```bash
# 1. free, no key: the newest 30 small commits as tasks (JSONL)
margincode-bench replay-tasks --repo ~/projects/my-repo --n 30 --out replay-tasks.jsonl
# 2. the plan: tasks, sessions, worst-case cost; nothing runs
margincode-bench replay replay-tasks.jsonl --model claude-sonnet-5-5 --hard-cap-usd 20 \
  --session-cap-usd 1 --check 'python -m pytest -q' --out bench/results/replay-sonnet
# 3. the same with --confirm (and --av-rev, as `run`); rerun the command to resume
# 4. one row per label, and the paired comparison of labels that ran the same task file
margincode-bench replay-report bench/results/replay-sonnet bench/results/replay-opus [--json]
```

**Tasks.** `replay-tasks` uses `mine`'s selection and goal cleaning: commits with one parent
(merges and root commits are skipped), not housekeeping (`merge`, `bump`, `docs`, `fmt`, ...),
whose cleaned message (trailers and links removed) is at least 20 characters, and that modify 1
to `--max-files` (3) non-test `.py`/`.ts`/`.tsx`/`.rs` files with at most `--max-lines` (200)
lines changed in them; a commit that changes only tests is skipped. `--since DATE` limits the
history. It is deterministic: the newest `--n` such commits in `git log` order, newest first. Each
task has the repo path, the commit, its parent, the goal, every file the commit changed split
into `source_files` and `test_files` (test files and test settings, the rule under "Scores"),
and the changed-line count. Paths are
read with `git diff -z`, so a path with spaces or non-ASCII characters is kept as it is (`mine`
itself still reads them as before). The file is an answer key (the real commit, its files, the
source repository): `--out` writes it mode 600; keep it where the agent cannot read it.
`replay` checks the file before anything runs: each name is lowercase letters, digits and `-`
(at most 40, so never a path), no name is used twice, and `commit` and `parent` are full commit
ids (40 hex digits, or 64 in a sha256 repository).

**Sessions.** `replay` turns each task into a `baseline` session of `run` (one rep): the same
scrubbed copy (`git clone`, checkout of the parent, collapsed to one orphan commit with every other
ref, the remote and the reflog removed and the objects pruned, so the real commit and everything
after it are not in the copy), the same agent command, isolation (`--agent-user`), cost
accounting, `rows.jsonl` and resume. The prompt is the goal after one fixed line: "Make the change
this commit message describes, in this working copy. Edit the files; do not commit." Sessions run
oldest task first, by commit time (an ancestor first at the same time), whatever the file's
order. `--confirm` needs `--hard-cap-usd`, which is also the run's budget; as in `run`,
`--hard-cap-usd`, `--session-cap-usd` and `--budget-usd` must be finite amounts above 0 (`inf`,
`nan`, 0 and negatives are refused), it refuses a `--session-cap-usd` above the hard cap, and sessions stop launching once the worst case so far
plus one session's cap would pass it (exit 2, the rest `skipped_budget`). `--keep-work` is
refused: a kept copy of a newer commit's parent holds the answer of every older task. One `--out`
per label (`--label`, default `VENDOR-MODEL`): a results directory holds one label, vendor,
model, task file, check, `--max-turns`, `--session-cap-usd` and `--price-per-mtok`.
`replay-meta.json` is written before the first session, so a rerun of an interrupted run with any
of them changed is refused rather than resumed into the same rows.

With `--agent-user`, the preflight also refuses to run while that user can read the task file or
enter its directory (as it refuses the source repository). It closes files only: the plan says
in one line that the network, `/tmp` and the environment the harness passes on stay open, and
that for a public repository the agent could fetch the real commit. Without it, the plan and
`--confirm` say so in one line: the agent runs as you and can read the task file and the source
repository, so numbers that matter need `--agent-user`.

**Scores**, per session, with no model call (`replay.jsonl`, `replay.md`):

- files: the files the agent left changed against the parent's tree (changed, removed, or new and
  not ignored by `.gitignore`), read through a scratch git directory that borrows the source
  repo's objects, never through the copy's own `.git` (an agent that commits or removes it is
  scored the same). Precision and recall against the real change's source files; the real
  change's test files are scored apart (`test_recall`). Precision is `n/a` when the agent
  changed no source file. Not scored, on either side: lock files (`Cargo.lock`,
  `package-lock.json`, `yarn.lock`, `pnpm-lock.yaml`, `poetry.lock`, `uv.lock`, `go.sum` and the
  like), changelogs (a name starting with `changelog`, `CHANGES.md`, `NEWS.md`), and what agent
  tools leave behind (anything under `.claude/`, `__pycache__/` or `.pytest_cache/`). A session
  that changed only such files changed nothing;
- test files and test settings: a path in a `test`, `tests`, `__tests__`, `spec`, `specs` or
  `testing` directory, a file named `test_*`, `*_test.py`, `*_tests.py`, `*_test.rs`, `*_test.go`,
  `*.test.ts(x)`, `*.spec.ts(x)`, `*.test.js(x)` or `*.spec.js(x)`, `conftest.py`, and the test
  runners' settings `pytest.ini`, `tox.ini`, `noxfile.py`, `jest.config.*`, `vitest.config.*`,
  `vitest.workspace.*`, `karma.conf.*`, `.mocharc*`, `playwright.config.*`, `cypress.config.*`,
  `phpunit.xml(.dist)`, `.rspec`, `nextest.toml`;
- `--check CMD`: run with `sh -c` in the working copy after the session (with
  `--check-timeout-secs`); exit 0 = passed, and a pass counts only if the agent changed
  something: the unmodified parent usually passes your tests, so a session that changed nothing
  is never a pass. Before the check, after the files are scored, the tests are the parent's
  again: every test file or test setting the agent changed or removed is put back as the parent
  has it, and every one it added is removed. A `.gitignore` the agent changed is put back first,
  so a new test cannot hide behind a new ignore rule. An agent cannot pass by deleting or
  weakening a test. A test that cannot be put back fails the check. The check runs code the
  agent wrote (your tests import its edits), so it gets only `PATH`, `HOME`, `USER`, `LOGNAME`,
  `LANG`, `LC_*`, `TERM`, `TMPDIR`, `TZ`, `CARGO_HOME` and `RUSTUP_HOME` from the harness's
  environment (no database URL, SSH agent or key). A variable it needs goes in the command
  itself, for example `--check 'DATABASE_URL=postgres://localhost/test pytest -q'`. Its output
  is kept up to 1 MiB in `verify.log`, and with `--agent-user` it runs as that user (the working
  copy lent again and taken back after). Without `--agent-user` it runs as you: run replay in a
  container you can throw away;
- whether anything changed at all, and cost, turns and wall time from the session's result event.

`replay-report` prints one row per label: sessions, failed sessions, invalid sessions, tasks not
run, changed-anything rate, the number of sessions that changed nothing, mean file recall and
precision, the rate of checks passed with a change with a 95% Wilson interval, mean and total
cost, mean turns. Only sessions that ended on their own are the model's results. A session
killed at `--session-timeout-secs`, with no result event, or with an error result (an API error;
running out of `--max-turns` or of the session cap is the model's own result) is counted as
failed. A session `run` marks invalid (the check could not run, for example) is counted as
invalid. A task the budget or the hard cap left unrun is counted as not run, and the report says
how many. These three are left out of every rate and mean, and the total cost holds everything
spent, theirs included. Result files from before these counts load as before, every session
counting. Two or more labels over the
same task file (by its sha256) are also compared on the tasks both ran: recall, cost, and, when
both ran the same check command, the check passed with a change by both, one or neither
(otherwise "different checks, not compared"). Under 10 sessions, 10 checked sessions (for the
check interval) or 10 paired tasks, a result is marked inconclusive, the rule `routing-profile`
uses.

**What it does not measure.**

- File overlap is not correctness. An agent can solve the task in other files, or touch the right
  files wrongly. The check command is the only correctness signal, and only as good as your tests
  at the parent commit (they do not contain the real change's new tests).
- A public repository's history may be in the model's training data: a good score there can be
  recall of the real commit.
- No Margincode memory arm yet. The store's notes may have been written after the change and would
  leak the answer; a memory arm needs "memory as of a date", which is future work.
- Without `--agent-user` the agent runs as you and could read the task file and the source
  repository itself, history included; use `--agent-user` for numbers that matter ("Agent
  isolation" above). Either way the check runs code the agent wrote: as you without it, as the
  agent user with it; a container you can throw away is the safe place for both.
- The check runs the parent's tests. A real commit that also changed tests (`test_recall` is not
  `n/a`) may need those changes to pass, so a right change can fail the check there. Test
  settings inside a general file (`package.json`, `pyproject.toml`, `setup.cfg`, `Cargo.toml`)
  are not put back: pick a check command that does not read its test command from a file the
  agent can edit, or read the changed files in `replay.jsonl`.
- Only `--vendor claude` runs with `--confirm`, since the hard cap relies on Claude Code's
  `--max-budget-usd`. Other models through an Anthropic-compatible endpoint run the same way with
  `--price-per-mtok`. Then the per-session limit is Claude Code's own estimate at Claude's prices,
  not that provider's price, so one session can cost more than `--session-cap-usd` and the run
  more than the hard cap. Set the caps with that provider's prices in mind.
- If the tool itself is killed during a session, that session's cost is never recorded, so a
  resumed run can pass the hard cap by up to one session each time it is resumed.

## The ten tasks

All from the bench repo, which is private, so the task files are not included. Each verify
command was confirmed to **fail at `base_rev` and pass at `fix_rev`** (2026-10-22, Python 3.13, a
fresh clone per check), and a rehearsal with an oracle `claude` that applies the real fix accepted
all 30 sessions (10 tasks × 3 arms) through the real daemon and hooks.

Notes on the choices:

- **Hidden tests decide acceptance.** Four tasks use the fix commit's own tests (one of them the
  repo's own tests for the feature, minus one on a private helper). Six of the real fixes had no
  test, so the benchmark has its own in `bench/tasks/files/`. They test behaviour through code
  that exists at `base_rev` and avoid helper names the fix invented. Where the fix's own tests
  need a name the agent cannot guess, the goal states it.
- **One task's `fix_rev` is not its base's child**: the feature commit's own tests patch helpers
  that only exist one commit later, where the next commit repaired them, so that commit is the fix.
- **Two tasks carry a dead end.** One is the dead end git history records: an earlier commit
  lowered a limit and the bug came back (the fix commit explains why). The other comes from its
  fix commit's message, which rejects one approach in favour of another. The plan asks for three
  dead-end tasks; history supports two, and no third was invented.
- **A second private repo was considered and left out.** It has no tests, and its only small fix
  with a checkable result still leaves type errors in the same files at the fix commit, so no
  verify command can tell its fix from its base.
- Models: every task uses `claude-sonnet-5-5`; change `model` in the task files to compare
  another.

## Metrics and the real event stream

Built from a real capture (Claude Code 2.1.308, `tests/fixtures/real_edit.jsonl`, paths and ids
removed):

- `{"type":"system","subtype":"init","cwd":…}` first; tool paths are made relative to `cwd`.
- One `{"type":"assistant","message":{"id":…,"content":[one block],"usage":{…}}}` event **per
  content block**, each repeating the message's id and usage. Messages are deduplicated by id.
  Their `output_tokens` lag the session's (91 summed over messages vs 469 in the result of the
  capture), so `tokens_total` comes from the `result` event's usage, and `tokens_to_first_edit`
  (summed over messages up to the first edit of a relevant file) undercounts output tokens.
- `stream_event`, `rate_limit_event`, `user` tool results and other `system` events are skipped.
- `{"type":"result","total_cost_usd":…,"num_turns":…,"usage":{…}}` last; without it (killed on
  timeout) the session is `truncated` and charged the per-session cap.
- Tokens exclude cache reads in every arm. Dead ends count `Edit.new_string`, `Write.content` and
  `MultiEdit.edits[].new_string` matching the pattern on a file matching the glob, once per call;
  `old_string` never counts, and edits made through Bash are not seen.

## Public task sets

| set | repo | tasks | build the repo |
|---|---|---|---|
| `bench/tasks-tallyho` | tallyho, a small Python library written for the benchmark: 25 modules in the package, 32 `.py` files with its tests (35 files in all) | 4 bugs, one file each, hidden pytest files | `bench/tallyho/make-repo.sh` |
| `bench/tasks-scholion` | this repository at `0a08e6e`, about 20k lines of Rust | 4 injected bugs, hidden integration tests | `bench/tasks-scholion/make-repo.sh` |
| `bench/tasks-relay` | tallyho | E4 knowledge relay: 10 tasks, each needing one lesson an earlier agent left (arms `baseline`, `notes`, `av`); see its README | `bench/tallyho/make-repo.sh` |
| `bench/tasks-relay-scale` | tallyho | E4 at scale: same ten tasks, pool is 10 real lessons + 290 noise notes (arms `notes`, `av`); see its README | `bench/tallyho/make-repo.sh` |
| [`bench/tasks-relay-reworded`](tasks-relay-reworded/README.md), [`-unanchored`](tasks-relay-unanchored/README.md), [`-reworded-unanchored`](tasks-relay-reworded-unanchored/README.md) | tallyho | the ten relay tasks with goals that share no search word with their lesson, lessons seeded with no anchor, or both; generated by [`tasks-relay/variants/make_sets.py`](tasks-relay/variants/README.md). For the free `first-packs` replay of [`results/2026-12-no-embeddings`](results/2026-12-no-embeddings/README.md), not for paid runs as they stand. Run once (2026-12-13, no agent, K without and E with `embeddinggemma-2`): 3 of 8 cells "embeddings matter for notes" (both unanchored cells with the original goal, and reworded anchored at N = 500), 5 "no difference"; a reworded, unanchored note reached the hooks in full in 0 of 10 tasks without embeddings and 1 of 10 with ([result](results/2026-12-no-embeddings/README.md#result)) | `bench/tallyho/make-repo.sh` |
| [`bench/tasks-relay-wrong`](tasks-relay-wrong/README.md) | tallyho | the five dead-end relay tasks, each task's own lesson replaced by its opposite, a confident wrong decision (`notes-wrong.toml`) | `bench/tallyho/make-repo.sh` |
| [`bench/tasks-relay-silent`](tasks-relay-silent/README.md) | tallyho | three tasks whose wrong note nothing in the repository contradicts | `bench/tallyho/make-repo.sh` |
| [`bench/tasks-m0`](tasks-m0/README.md) | tallyho | M0's three silent wrong-note tasks, under one pool (`notes-silent.toml`) | `bench/tallyho/make-repo.sh` |
| [`bench/tasks-heldout`](tasks-heldout/README.md) | tallyho | five held-out silent wrong-note tasks with their own pool (M2 stage B, amendment 3) | `bench/tallyho/make-repo.sh` |
| [`bench/tasks-stale`](tasks-stale/README.md) | tallyho, branch `stale` | three notes that were true on `main` about code one commit on `stale` changed (`relay_rev`); run once (2026-12-12, Haiku 5.5): uninformative, every arm, `cold` included, 30 of 30 (a ceiling), so nothing is shown either way about the mark; the pre-registered rule scores it "A loss for av" at +0.0 points, and "uninformative" is a reading made after the run (the pre-registration had no rule for tasks too easy) ([result](results/2026-12-stale-notes/README.md)) | `bench/tallyho/make-repo.sh` |
| [`bench/tasks-stale2`](tasks-stale2/README.md) | tallyho, branch `stale2` | seven notes, true on `main`, about a module the task does not edit; one commit each on `stale2` makes them false. Built and checked for free; piloted on 2026-12-13 (Haiku 5.5, `cold` and `notes`, 5 each): every task 5 of 5 in both arms, so by the pilot's rule 0 of 7 entered ("the stale notes did not mislead") and nothing is registered ([pilot result](results/2026-12-stale-notes-2/README.md#pilot-result), [plan](results/2026-12-stale-notes-2/PILOT.md)) | `bench/tallyho/make-repo.sh` |
| [`bench/results/2026-12-public-replay`](results/2026-12-public-replay/README.md) | pallets/click, BurntSushi/ripgrep, sharkdp/fd, sindresorhus/ky and honojs/hono at pinned commits (encode/httpx gave 0 tasks) | 50 real past commits since 2026-07-01, mined with `replay-tasks` (10 per repository), for `replay` cold: Haiku on all, Sonnet on 25, a local model; pre-registered, not run, check not yet verified on the parents | its README, step (2) |

Each script writes the repo where the task files expect it (`~/bench-repos/…`). The committed
runs under `bench/results/` name Claude Code 2.1.311 to 2.1.325 (in their `meta.json`, reports and
READMEs). The tallyho
tasks need a Python with pytest at `~/bench-work/venv`. The margincode tasks build Rust in every
session: export `AV_TEST_DATABASE_URL`, and `CARGO_TARGET_DIR` only when sessions run one at a
time (two checkouts of one repo sharing a target dir run each other's test binaries; inside an av
task, `av validate` and the hooks use the workspace's own `target/` anyway). Each
session's copy is removed after verify unless you pass `--keep-work`, so disk use stays at
about the sessions running at once (a margincode copy is about 1 GB). The tallyho and margincode tasks use `claude-haiku-5-5`; the relay
tasks use DeepSeek (`bench/tasks-relay/README.md`).

```bash
bench/tallyho/make-repo.sh && python3 -m venv ~/bench-work/venv && ~/bench-work/venv/bin/pip install pytest
margincode-bench check bench/tasks-tallyho
margincode-bench run bench/tasks-tallyho --reps 10 --arms baseline,av --budget-usd 5 \
  --out bench/results/$(date +%F)-tallyho $COMMON --confirm
```

### Haiku runs (2026-10-27)

`bench/results/2026-10-27-haiku/README.md` has the numbers, the analysis and the fixes they led
to. In short: on tallyho, av used to cost more than plain git (+21% tokens). Agents never called
the MCP tools, and the extra cost came from the pack. It repeated the goal and pasted bodies
Claude Code reads again before every edit, and a cold start pulled in nothing the target uses.
After the fixes, av matches baseline on cost with 13% fewer turns; it still uses about 6% more
tokens.

