# Pre-registration: models on real past changes of public repositories, 2026-12-17

**Prepared, not run.** This file fixes the question, the tasks, the models, the check, the money
and the decision rules before any session. No paid session and no model session has run. The
free steps that ran when this file was written: cloning the six repositories and mining the
tasks with `margincode-bench replay-tasks` (`README.md`, "How the tasks were made"). The check
command has not run on any commit. Anything that turns out differently is a deviation written in
`README.md` before the step it changes, not an edit here.

**What this measures, and what it does not.** Each model gets a real past change of a public
repository as a task, with no memory: the tree as it was just before the commit, and the commit
message as the goal. This measures models on real past changes. It does not measure Margincode's
memory: `replay` has no memory arm yet, so every session is cold. A memory comparison is a later,
separate registration.

## Question

**Q. On small real changes from five public repositories, how often does each model's change pass
the repository's own tests, and at what cost?**

## Tasks

Mined with `margincode-bench replay-tasks --n 10 --since 2026-07-01` (defaults `--max-files 3`,
`--max-lines 200`) from each repository at a pinned commit, the head of its default branch when
it was cloned on 2026-12-17 (`repos.json`). Full clones: a shallow clone changes the list (below).

| repository | pinned commit | non-merge commits since 2026-07-01 | commits the rule keeps | tasks |
|---|---|---|---|---|
| [pallets/click](https://github.com/pallets/click) | `656c391b60c93f2cb052967f7e9c66a8d678900d` | 97 | 46 | 10 |
| [encode/httpx](https://github.com/encode/httpx) | `e347fb5e93b91f7cf63a575f595f33db8d90fe20` | 6 | 0 | **0** |
| [BurntSushi/ripgrep](https://github.com/BurntSushi/ripgrep) | `3e85c6c148fdce38a99ceeb9d2780dc7b03b4a4f` | 162 | 61 | 10 |
| [sharkdp/fd](https://github.com/sharkdp/fd) | `d5e53849ce96ee1dd8a9a8daa50942bc820d7811` | 119 | 31 | 10 |
| [sindresorhus/ky](https://github.com/sindresorhus/ky) | `1feef4d0774c3704a5bf1e36f3c9f4e10367b72a` | 112 | 72 | 10 |
| [honojs/hono](https://github.com/honojs/hono) | `aa9467bcdbb4fc82e2b94c12d6d7cf2692c432d6` | 377 | 206 | 10 |

**50 tasks, not 60.** httpx has six commits since 2026-07-01 and none passes the rule (release,
version and repository-file changes). It is recorded with 0 tasks and is not padded from another
repository. `tasks.tsv` lists the 50: repository, subset, name, commit, parent, committer date,
changed lines and the number of source and test files.

**The selection rule, as the tool applies it** (`crates/margincode-bench/src/mine.rs`,
`replay.rs`, `margincode-core/src/history.rs` and `outcome.rs` at this file's commit):

1. `git log --no-merges --since=2026-07-01` from the pinned commit, in `git log` order (newest
   first). `--since` is the committer date: one task (`ripgrep-b674410`) was authored on
   2026-05-25 and committed on 2026-11-22.
2. A commit is skipped if it does not have exactly one parent; if its subject is housekeeping (it
   starts with the word merge, revert, bump, release, chore, doc, docs, style, ci, build, deps,
   format, fmt, lint, typo or wip, or with "update/upgrade dependency/dependencies/deps", or
   contains the word typo, clippy, rustfmt, prettier, black, ruff, formatter or eslint; case
   ignored); or if its message, with trailers and links removed, is under 20 characters.
3. The files are read with `git diff --name-status --no-renames -z PARENT COMMIT`. The commit is
   kept only if it **modifies** (status `M`) 1 to 3 files that end in `.py`, `.ts`, `.tsx` or
   `.rs` and are not test paths (a directory `test`, `tests`, `__tests__`, `spec`, `specs` or
   `testing`; a file `test_*`, `conftest.py`, `*_test.py`, `*_tests.py`, `*_test.rs`,
   `*.test.ts(x)`, `*.spec.ts(x)`). Added, removed and other files do not count toward this, and
   a commit may change them too.
4. The lines added and removed in `.py`, `.ts`, `.tsx` and `.rs` non-test files, any status,
   must be at most 200.
5. The first 10 kept commits are the tasks, newest first. Their file order is the order above,
   per repository. `replay` runs them oldest first by commit time, whatever the file order.

A shallow clone (`--shallow-since=2026-06-01` was tried first) gives a different list: a commit
at the shallow boundary has no parent in the clone, so step 2 skips it as a root commit, and
fd's and httpx's boundaries fell inside the window. Only full clones are registered.

**Two task files.** `replay-report` compares two labels only when they ran the same task file
(by its sha256), and `replay` has no option to run part of a file. So the 50 tasks are split
once, now: **file A** holds the first 5 tasks of each repository in file order (25 tasks),
**file B** the other 5 of each (25 tasks). Both are written from the mined files with the
commands in `README.md`, step (2).

## The check

One command for every task: `sh /srv/bin/public-replay-check.sh`, the file `check.sh` beside this
one, sha256 `06a1baa803eba50edb5d3aa72fe8ed2bf4b8acd2996c9169c5e2375590238ccd`. It
picks the repository by a file every task's parent has (checked for all 50 parents) and runs:

| repository | command (inside `check.sh`) |
|---|---|
| click | `PYTHONPATH=src /srv/pubvenv/bin/python -m pytest -x -q -p no:cacheprovider tests` (a venv with pytest only) |
| ripgrep | `CARGO_HOME=$HOME/.cargo cargo test --workspace --locked -q` (tasks touch `crates/*`, which plain `cargo test` at the root does not test) |
| fd | `CARGO_HOME=$HOME/.cargo cargo test --locked -q` |
| ky | `npm install --ignore-scripts --no-audit --no-fund --no-package-lock`, then `npx tsc --project tsconfig.test.json`, then `npx ava` (ky's `test` script without `xo`, the linter, and without the build) |
| hono | `corepack pnpm install --frozen-lockfile --ignore-scripts`, then `pnpm exec tsc -p tsconfig.spec.json`, `pnpm exec vp test --run --project main` and `pnpm -r --filter './adapters/*' run test` (three tasks change `adapters/`) |
| httpx | none: no task. Proposed for a later list: `python -m pytest -x -q` |

**Not yet verified to pass on any parent commit.** These are proposals. ky's `ava` may run
browser tests that need Playwright's browsers; hono's `vp` project name may be wrong; any of them
may need a tool the container lacks. The installs need the network.

**The parent gate (registered).** Before any paid session, the check runs once on each task's
parent commit with no agent: as the agent user, with the check's environment, a 1200 s limit
(`README.md`, step (3)). A task whose parent fails is dropped and listed in
`parent-gate.tsv`, in this directory, with its result. A dropped task is not replaced, and the
subset of file A is not refilled.

The commands in `check.sh` may be corrected only before the first paid session, and only to make
a repository's own test suite run (a missing tool, a wrong option), never to drop a test that
fails. Each correction is a deviation in `README.md` with the new sha256, and the gate is then
run again on every task with the corrected file. A repository whose parents all fail after that
is reported with 0 tasks run.

## Arms and models

One arm: **cold** (the harness's `baseline` arm: a scrubbed copy of the parent's tree with one
commit and no history, the goal after the line "Make the change this commit message describes,
in this working copy. Edit the files; do not commit."). One session per task and model.

| label | model | tasks | `--session-cap-usd` | `--hard-cap-usd` | worst case |
|---|---|---|---|---|---|
| `haiku-a` | `claude-haiku-5-5` | file A, 25 | 0.08 | 2.00 | $2.00 |
| `haiku-b` | `claude-haiku-5-5` | file B, 25 | 0.08 | 2.00 | $2.00 |
| `sonnet-a` | `claude-sonnet-5-5` | file A, 25 | 0.15 | 3.75 | $3.75 |
| `local-a`, `local-b` | `LOCAL_MODEL`, decided before the run | files A and B | 1 (nominal) | 50 (nominal) | $0 |
| GPT | none | - | - | - | not run: no adapter yet |
| Grok | none | - | - | - | not run: `replay --confirm` needs `--hard-cap-usd`, which refuses `--vendor grok` |

The model ids are the ones this repository's bench already uses: `claude-haiku-5-5`
(`bench/README.md`, the tallyho and margincode task sets;
`../2026-12-stale-notes/PREREG.md`) and `claude-sonnet-5-5` (`bench/README.md`, the replay
example and the ten tasks; `crates/margincode-bench/src/main.rs`, a default;
`crates/margincode-bench/src/conflict.rs`, `MODEL`).

**The local model.** One open model, served on the owner's PC by Ollama through its
Anthropic-compatible API, with `--price-per-mtok 0,0,0,0`, on files A and B, only if the PC can
run it. Its exact Ollama name and digest (`ollama show`) are written in "Build" and in each
`replay-meta.json` before its first session. A model whose name ends in `:cloud`, or any model
not running on the PC, is not allowed: it is not local and may cost money. If no model runs, the
column says "not run".

**Common to every session.** Claude Code **2.1.318** (`DISABLE_AUTOUPDATER=1`), the version of
`../2026-12-stale-notes/`; `--agent-user benchagent`; `--max-turns 40` and
`--session-timeout-secs 1800` (the defaults); `--check-timeout-secs 1200`; no `--keep-work`
(`replay` refuses it). `ANTHROPIC_DEFAULT_HAIKU_MODEL`, `ANTHROPIC_SMALL_FAST_MODEL` and
`CLAUDE_CODE_SUBAGENT_MODEL` are set to the label's model, so one label is one model. If 2.1.318
does not run a model, the version used instead is a deviation, written before that label's first
session.

## Money

- **At most $10 in total**, everything included. The three paid labels' worst cases sum to
  $2.00 + $2.00 + $3.75 = **$7.75**. Each paid session gets Claude Code's
  `--max-budget-usd` at its label's session cap, and `replay` stops launching sessions once the
  worst case so far plus one session's cap would pass the label's hard cap.
- **The key's own limit.** The Anthropic key is set in the console to a spend limit of $10 or
  less (or holds at most that much credit) before the first session. It is the one hard bound:
  Claude Code checks its budget after a turn, so one session can pass its cap by the cost of its
  last turn, and a label by that much more than its hard cap.
- **The local label spends nothing.** Its shell has no Anthropic key (`unset ANTHROPIC_API_KEY`)
  and `ANTHROPIC_BASE_URL` names the Ollama server. Its caps are nominal: `replay --confirm`
  needs `--hard-cap-usd`, and with it every session gets `--max-budget-usd`, an estimate Claude
  Code makes at Claude's prices for a model it does not know. $1 per session and $50 per file are
  chosen so that the estimate is unlikely to end a session or stop the run; whatever it does is
  the same for every local session and is reported (sessions that end with
  `error_max_budget_usd`, and tasks not run).
- **A registered limitation, not to be loosened after seeing data.** $0.08 for Haiku and $0.15 for
  Sonnet may be too tight for some real fixes. A session that hits its cap ends with
  `error_max_budget_usd`, and that counts as the model's result, as `replay` already counts it.
  The caps are not raised during or after the run. Tasks the hard cap leaves unrun are counted
  as not run.

## Outcomes (fixed now)

**Primary:** per model, the share of tasks where the check passed with a change (`check_passed`
and `changed_any`: a session that changed nothing never passes), over its valid sessions (`ok`),
with its 95% Wilson interval. Beside it, always: failed, invalid and not-run sessions. Haiku and
the local model are pooled over files A and B.

**Secondary:** per model, mean file recall and precision against the real change's source files;
mean cost per valid session; total cost (every session); cost per passed task (total cost over
passes). The per-repository pass counts are descriptive only.

The numbers come from `replay-report` (one row per label, pairs per task file) and `analyze.py`
(the pooled rows, the paired sums, cost per passed task and the rules below). `analyze.py` was
written now and tested on made-up rows (`fixture-made-up/`, `expected.txt`), whose per-label
counts and pairs match `replay-report` on the same directories.

## Decision rules (fixed now)

These guard against mistakes this project made before.

- **(a) Ceiling and floor.** If every model shown passes 90% or more of its tasks, or every model
  shown passes 10% or less, the result is reported as **"cannot discriminate"** and no ranking is
  claimed. (`../2026-12-stale-notes/` reached 30 of 30 in every arm and had no such rule.)
- **(b) Too few sessions.** A model with fewer than 20 valid sessions is **"not shown"**: its
  counts are printed, its share is not, and it is in no comparison.
  **Sonnet is not paid for when it could not be shown** (added 2026-12-17, before the parent gate
  and before any session): Sonnet runs only file A. If the parent gate leaves fewer than 20
  tasks in file A, Sonnet is not run and is reported as "not run: too few tasks after the gate".
- **(c) Paired only.** Two models are compared only on the tasks both ran as valid sessions,
  in results directories with the same task file and the same check command. A is ranked above B
  only if they share at least 10 such tasks, rule (a) did not fire, and on those tasks A passed
  more of the tasks they disagree on, with an exact two-sided sign test (McNemar's exact test) at
  p < 0.05. Otherwise: "no difference shown". With 25 shared tasks this test finds only large
  differences; that is accepted now.
- **(d) No relabelling after the data.** Tasks, labels, rules and the meaning of a pass do not
  change after the first session. A reading made after the run goes in a separate section of
  `README.md` headed "Readings after the run", and is never the result.
- **(e) Known leak, stated as a threat.** These repositories are public. A model may have seen
  the real commits in training, and an agent has the network (`--agent-user` closes files, not
  the network), so it could fetch the real commit. Every task was committed between 2026-10-08
  and 2026-12-14; author dates go back to 2026-05-25 (`ripgrep-b674410`). Whether that is after
  each model's training cutoff is not known here: the cutoffs Anthropic publishes for the two
  models are written in "Build" before the run, and this may not hold. The agent's tool calls are
  searched after the run for fetches of the real history (`README.md`, step (7), a fixed
  pattern); the count is reported beside the result, and no session is removed for it.

## Validity and missing sessions

As `replay` counts them: a session killed at its timeout, with no result event, or with an API
error is **failed**; one the harness marks invalid (the check could not run) is **invalid**; a
task the hard cap left unrun is **not run**. None is retried, replaced or edited. A command
stopped by an infrastructure error (no row written) is fixed and run again, which resumes. If
any of the first five sessions of `haiku-a` is failed or invalid for a reason that is not the
model's (the check, isolation, the container), the run stops there, and the fix is a deviation.

## Limits, written down now

- Fifty tasks from five repositories (Python, Rust, TypeScript), one agent (Claude Code), one
  session per task and model.
- The check runs the parent's tests. A real change that also changed tests (34 of the 50) may
  need those to pass, so a right change can fail; and a behaviour-preserving refactor (several
  click tasks, for example "Make parse args private.") passes with almost any change that keeps
  the tests green. Neither is corrected for.
- Two click tasks remove public names whose deprecation tests are in the parent's tests: a
  faithful change fails the check there.
- File overlap is not correctness; the check is the only correctness signal.
- The installs in the check (crates, npm, pnpm) resolve at run time. ky has no lock file, so its
  dependencies can change between sessions.
- The local model's per-session limit is an estimate at Claude's prices, not a real price.

## Results

No result is written anywhere before the run.

## Commands

The registered commands are `README.md`'s "The run, step by step", steps (0) to (7), at this
file's commit. They run inside one harness container on the owner's PC, never on the PC outside
it. A command run differently is a deviation in `README.md`.

## Build

`check.sh` sha256 at this file's commit: `06a1baa803eba50edb5d3aa72fe8ed2bf4b8acd2996c9169c5e2375590238ccd`.

To be filled in, and committed, before the first paid session: the commit the harness is built
from (`--av-rev`), the sha256 of `margincode-bench`, the container and its image, Node, Python
and pytest versions, Claude Code's version, the parent gate's result (`parent-gate.tsv`) and the
final task counts per file, the published training cutoffs of `claude-haiku-5-5` and
`claude-sonnet-5-5`, the local model's Ollama name and digest (or "not run"), and the key's
spend limit (at most $10) with the spend so far this month against it.
