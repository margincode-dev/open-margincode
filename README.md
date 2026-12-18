# Margincode

**One memory for all the coding agents you pay for, and it stays right as it grows.** Margincode
pins one-line notes (decisions, and what didn't work) to the code they are about, and hands
whichever agent comes next a small brief built from them.

[![GitHub stars](https://img.shields.io/github/stars/margincode-dev/open-margincode?style=social)](https://github.com/margincode-dev/open-margincode/stargazers)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Release](https://img.shields.io/github/v/release/margincode-dev/open-margincode?include_prereleases)](https://github.com/margincode-dev/open-margincode/releases)

[![A recorded run, no tasks: av init seeds the memory from CLAUDE.md and git history, a dead end and a decision are recorded under Claude Code's name, and Codex's session-start hook prints them](docs/img/memory-demo.gif)](https://open.margincode.dev/memory-demo)

<sub>A replay of the real `av` binaries. No Claude Code or Codex session ran: a script typed their commands and fed their hooks. [Watch it with captions](https://open.margincode.dev/memory-demo).</sub>

Measured in the open: with an earlier agent's lessons, 30 of 30 runs accepted against 18 of 30
without them, and a hand-kept `NOTES.md` did as well ([run](bench/results/2026-10-29-relay-lean/));
with 500 unrelated notes stored, 39.9 % cheaper per accepted task than a flat `NOTES.md`
([run](bench/results/2026-11-e4-scale/)). For one agent alone it is not shown to cost less.
[All results, including where it lost](#does-it-help).

**Try it in a minute.** In Claude Code:

```bash
claude plugin marketplace add margincode-dev/open-margincode
claude plugin install margincode@margincode
```

then say *"set up Margincode for this repo"*. Or by hand: install with the one-line script in
[Try it](#try-it), then `cd your-repo && av init`. Free and open source (MIT), no account, no
Docker; the daemon brings its own Postgres.

## A short story

**Monday.** Claude Code spends an hour on a flaky network call. First it tries the obvious fix,
a retry library, and finds out the library isn't installed in production. Then it finds the real
fix, gets halfway, and runs out of context.

**Tuesday.** Codex picks the job up. Git shows it a diff and nothing else. So it reads the whole
repo again, reaches for the same retry library, hits the same wall, and burns the same hour.

**Tuesday, with Margincode.** Codex opens the task and gets a one-page brief: the goal, what's done,
*"tried the retry library: not installed in prod, don't"*, and the three files that matter. It
starts where Claude stopped. Gemini reviews the work, and the reviewer merges it.

Git remembers **what** changed. Margincode also remembers **why**, and **what didn't work**, and
hands it to whichever agent comes next.

**[Watch the recorded run](https://open.margincode.dev/demo)**

[![A recorded run: Codex's brief leads with Claude's decision and dead end](docs/img/demo.gif)](https://open.margincode.dev/demo)

## Why it exists

Many developers now pay for more than one agent subscription, such as Claude Code, Codex, Gemini, Grok, Cursor or Antigravity, because each model is better at something different. Today those agents cannot share what they learned about your code, so every handoff between them is a diff with no reasoning, and each one starts from zero and repeats the dead ends of the others. Margincode gives all your subscriptions one repository, one backlog and one shared memory, so the next agent, from any vendor, starts where the last one stopped.

The memory crosses vendors: Claude Code starts a job, Codex picks it up from the brief, Gemini
reviews it, and the reviewer merges.

*σχόλιον (margincode): a note written in the margin of a manuscript. Margincode keeps notes in the
margins of your code, so your AI agents stop forgetting.*

## What you get

- **Notes in the margin.** Agents leave one-line notes (decisions, dead ends) pinned to the code
  they touched. When any agent opens that file later, the note comes with it.
- **A brief instead of a re-read.** Every agent starts from a small brief, sized to a token
  budget: the goal, the history that matters, and the code to look at.
- **One backlog for all your agents.** Claude Code, Codex, Gemini, Cursor, Grok, Antigravity and OpenCode share it. Each
  takes the work it's best at, another agent reviews it, and the reviewer merges.
- **A dashboard** at `http://localhost:7420/ui` to watch them work.
- **A disk that stays lean.** Workspaces of merged and abandoned tasks are removed after an hour
  with their build output, a Rust repo's tasks build lean (a fifth of the disk of a default
  `cargo test`, each task in its own target dir), and the hooks tell an agent what it left outside
  its workspace. `av disk` shows where the space went; `av gc` reclaims it.

It runs on your machine. No Docker and no account, and it never sees your model keys.

## How it compares

| | Margincode | Claude Code memory | claude-mem | Beads | Entire | `NOTES.md` by hand |
|---|---|---|---|---|---|---|
| Agents from other vendors share it | yes: an MCP server for any client; hooks for Claude Code, Codex, Grok Build and Cursor, a hooks plugin for OpenCode; MCP only for Gemini CLI and Antigravity | `CLAUDE.md` can be an `AGENTS.md` other agents read; auto memory is Claude Code's and machine-local | yes: Claude Code, Codex, Cursor, OpenCode and more | yes: `bd setup` for Codex, Claude, Cursor and more | records Claude Code, Codex, Cursor and more; resuming in another agent not stated | yes, if each agent is told to read it |
| Notes anchored to code | yes: a path or `path:Symbol`, marked when that code changes | rules scoped by path glob; auto memory not stated | not stated | not stated | to commits, by a trailer | no |
| A wrong note is corrected or retired | yes: `av record --supersedes` | you or Claude edit or delete the files | not stated | `bd close`, `bd update`, a `supersedes` link | not stated | edit the file |
| Brief cut to a token budget, no model call | yes: 800 tokens by default, deterministic | first 200 lines or 25 KB of `MEMORY.md`; Claude writes auto memory | a second agent writes observations and summaries; a count limit, no token budget stated | `bd prime`; no token budget stated | not stated | no: the agent reads the whole file |
| Works with no daemon or server | **no**: a daemon with its own Postgres | yes: plain files, built in | no: a local HTTP worker and SQLite | yes: Dolt runs in-process (a server mode exists) | hooks and git; no daemon mentioned | yes |
| Setup | install script, `npx margincode@latest install`, Homebrew or cargo-binstall, then `av init` per repo (or Docker for the daemon) | none, built in | `npx claude-mem install` | `brew install beads`, then `bd init` | `brew install --cask entireio/tap/entire`, then `entire enable` | none |
| Changes how you use git | **yes**: each job is an av task in its own workspace, and a merge moves Margincode's `main`, not your checkout | `CLAUDE.md` is a file in the repo, shared through source control; auto memory lives outside it | not stated | `bd init` writes `AGENTS.md`; `--stealth` turns off its git hooks; syncs over `refs/dolt/data` on your remote | git hooks, a commit trailer, checkpoint refs pushed with your code; no commits on your branch | a file in the repo |
| One agent alone costs less | **not shown**: 7 % more in the tracker run of 2026-11-21 ([Does it help?](#does-it-help)) | not measured here | not measured here | not measured here | not measured here | not measured here |

From each project's own page, read on 2026-11-28:
[Claude Code memory](https://code.claude.com/docs/en/memory),
[claude-mem](https://github.com/thedotmack/claude-mem),
[Beads](https://github.com/gastownhall/beads), [Entire](https://github.com/entireio/cli).
"Not stated" means that page does not say; "not measured here" means this repository has no run
of it.

## Does it help?

Measured so far, including where it didn't help:

- On a small Python repo, Claude Code needed **12.9 % fewer turns per task at the same cost**
  (October 2026, [benchmark](bench/results/2026-10-27-haiku/)).
- On the openevaluations tracker's run of 2026-11-20, on the same four tasks and model, release
  0.0.2 cost more than plain Claude Code: $0.0679 against $0.0540 for a leg of 12 sessions, too
  few for a claim. In that run every session was stopped once after its final answer and asked to
  record what it had changed, and its first record was refused for length. Both are changed in
  release 0.0.4
  ([report](https://github.com/vinhqbui/openevaluations/blob/main/docs/results/2026-11-20-tracker-haiku.md)).
  On the run of 2026-11-21, release 0.0.4 cost $0.0580 against $0.0545 for plain Claude Code on
  the same day, again a leg of 12 sessions and too few for a claim: 7 % more when paired by task
  (95 % interval 1 % to 14 %), with 20 % more billed tokens and 10 % fewer turns, and no session
  was stopped. The two runs differ in day and in Claude Code version
  ([report](https://github.com/vinhqbui/openevaluations/blob/main/docs/results/2026-11-21-tracker-haiku-margincode-0.0.4.md)).
- When one agent's lessons were passed on to the next (Claude Code on DeepSeek Flash, 10 tasks ×
  3 runs, one lesson per task written for the benchmark), cost per accepted task dropped by
  **42.2 %**, and 30 of 30 runs were accepted instead of 18. A hand-written `NOTES.md` did as well
  (Margincode 1.8 % cheaper), so this is the lessons, not Margincode ([results](bench/results/2026-10-29-relay-lean/)).
- With 500 unrelated notes next to the ten that matter, cost per accepted task on DeepSeek Flash
  was **$0.0143 with Margincode against $0.0237 with a flat `NOTES.md`, 39.9 % less**. Without
  the extra notes the two cost the same ($0.0125 and $0.0126). Both had 30 of 30 runs accepted, so
  this shows cost, not solve rate ([results](bench/results/2026-11-e4-scale/)).
- With a wrong note in memory, on Claude Haiku 5.5 (3 tasks × 10 runs), **30 of 30 runs were
  accepted on the build where agents can correct records** (`av record --supersedes`, and the pack
  says records are claims to check), against 11 of 30 on the build before. All of the difference
  is on two of the three tasks. The same note in a `NOTES.md` got 12 of 30, and no note at all 30
  of 30. 15 of the 30 Haiku runs superseded the note, and all 30 were accepted. On Claude Sonnet
  5.5 the two builds got 30 and 10 of 30
  ([results](bench/results/2026-11-14-m0/)). On DeepSeek Flash, on one task, the same change went
  from 2 of 30 to 12 of 30, still below a `NOTES.md`'s 28 of 30
  ([results](bench/results/2026-11-wrong-lesson-3/)).
- Not measured yet: large repositories.

Every run about wrong, reverted and irrelevant notes, wins and losses, is in one table in
[Can you trust the memory?](docs/trusted-memory-benchmark.md).

## Try it

**The easy way: ask Claude.** Add the Margincode plugin to Claude Code once:

```bash
claude plugin marketplace add margincode-dev/open-margincode
claude plugin install margincode@margincode
```

The plugin carries Claude Code's four av hooks (the pack at session start, other tasks' records
when a file is opened, checkpoints after edits, the record check at stop) and three skills. The
hooks do nothing until `av` is installed; until then a new session gets one line saying setup
is needed. Then open Claude Code in your repository and say *"set up Margincode for this repo"*
(or run `/margincode:setup`). Claude installs the binaries and runs `av init --claude-plugin`,
which starts the daemon, adds the repository and registers the `av` MCP server with
`claude mcp add`, leaving the hooks to the plugin; then it checks that everything works and asks
you to restart Claude Code. `/margincode:team` sets up several agents to share one backlog, and
`/margincode:doctor` fixes a setup that isn't working.

**By hand** (Linux, macOS on Apple silicon, or Windows through WSL):

```bash
curl -fsSL https://raw.githubusercontent.com/margincode-dev/open-margincode/main/scripts/install.sh | sh
# or, with Node 18.17+: cd your-repo && npx margincode@latest install   (the same binaries, then av init)
cd your-repo && av init                       # starts Margincode, adds this repo, connects Claude Code (hooks + MCP)
av init --for codex --for gemini --for cursor # the same for other agents (also grok, antigravity, opencode)
```

Used claude-mem? `av import claude-mem` brings its notes into the repo as unchecked drafts
([how](docs/reference.md#import-from-claude-mem)).
`av export -o memory.ndjson` writes every record, with its task and verdicts, in an open,
[documented format](docs/record-format.md), with no account.
`av check-rules` lists what your `CLAUDE.md` or `AGENTS.md` names that the repo no longer has (paths, scripts, make targets), with no daemon ([how](docs/reference.md#checking-rule-files-av-check-rules)).

Reviewers see it too: `av pr-check --base origin/main --pr` posts what memory says about the
files a pull request touches, dead ends first, with or without tasks
([CI workflow](integrations/github/README.md#memory-on-any-pull-request-av-pr-check)).

To see it work first, with no model and no API key: [`examples/relay`](examples/relay) hands a task
from one agent to another, and [`examples/wrong-note`](examples/wrong-note) corrects a wrong record.

**A daemon someone else runs** for your team: if its address offers a sign-in, run
`av login https://ADDRESS` in your repository. It opens the browser, waits for you to approve
there, keeps the token in `~/.margincode/credentials.json` and does what `av init` does; every
`av` run in that repository then uses it. A daemon with only a shared token: set `AV_URL` and
`AV_TOKEN`, then `av init`.

Restart your agent, then ask it to *"start an av task to …"*. Open `http://localhost:7420/ui` to
watch. A merge moves Margincode's own `main`, not your checkout's: `av repo backup NAME --remote URL`
pushes it to a git remote after every merge (a bare repo or GitHub; add `--branch av-main` to get
a branch you can open a pull request from), and `av log --repo NAME` shows it.

**Let the agent lead a team.** In our own use, one Claude Code or Grok session pointed at one av
task at a time, carried by the hooks, does the task but loses the thread between tasks. What
works better is to ask the session to run the backlog as a lead: *"take the av backlog: start a
subagent per task, monitor them, review what comes back and keep going"*. The session and its
subagents count as one agent to Margincode (the same name on every call), so it never reviews its
own work; another agent does. Size backlog items as whole jobs with a definition of done, not
single steps. We have not benchmarked this; it is what the project itself is built with.

Other channels ([details](docs/install.md)):

```bash
cargo binstall --git https://github.com/margincode-dev/open-margincode margincode-cli   # prebuilt, no compile
brew tap margincode-dev/open-margincode https://github.com/margincode-dev/open-margincode && brew install margincode
docker run -d -p 127.0.0.1:7420:7420 -e AV_LISTEN_OPEN=1 -v margincode:/data ghcr.io/margincode-dev/open-margincode
```

## ⭐ If it helps, star it

Margincode is a small open-source project. If it saved your agents a re-read, a
[star](https://github.com/margincode-dev/open-margincode/stargazers) is how other people find it.
Bugs and ideas are welcome in [issues](https://github.com/margincode-dev/open-margincode/issues).

## What's new

**New in 0.0.11:** a record says how it was written and whether its task's agents had read
outside content (web, MCP, downloads), and packs, `av pr-check` and `av search` mark one that came
after outside content. Dreams treat what they read as data and can hold a record that tries to
steer its readers (`suspect`), and a Claude Code dream gets fewer tools. Held words stay held on
the task and verdict routes, the write screen holds more kinds of steering text,
a person can hold any record by hand (`av hold`), `av export --no-held` writes the records
without the held ones, and a daemon built on Margincode can refuse the sessions list
(`Guarded::ReadSessions`). **In 0.0.10:** `av export` writes every record in an open format (`docs/record-format.md`),
`av pr-check` puts the repository's memory on any pull request (with a GitHub workflow), the
daemon notes which agent tool and model each session ran, and `margincode-bench replay` tries an
agent and model on your repository's own past changes. A record that reads as an attack on
other agents is held for a person, `av check-rules` finds what rule files name that the code no
longer has, and a check command from the daemon runs only once a person approved it on the
machine (see the upgrade note in `CHANGELOG.md`). **In 0.0.9:** memory works without tasks: in your own checkout, `av record` and the
session-start hooks of Claude Code, Codex, Grok Build, Cursor and Antigravity use the
repository's memory, and `av init` fills it on day one from `CLAUDE.md`, `AGENTS.md`, Cursor's
rules and git history. Codex and Cursor get av's hooks, the
Claude Code plugin carries hooks and MCP, `av import claude-mem` brings its notes in, and
`npx margincode@latest install` installs in one line. **In 0.0.8:** `av login URL` signs in at a shared daemon in the browser, a profile can be
paused, Antigravity gets its own hooks, and the pre-read hook and `why`/`search` show the same
flags and verdict marks as the pack. **In 0.0.7:** `av init` works against a daemon on another machine, and an MCP session opened
in a checkout finds its task. A dream accounts for every item it is handed, hands judged records
after the ones no one has judged, can run when it is due (`av dream --if-due`, `av watch
--dream`), and starts its agent on Windows. **In 0.0.6:** agents ask a person instead of guessing (`ask`, `av ask`), and a person answers
with `av answer`. First packs find the files a goal names. Each hook waits on the daemon for at
most its own budget, so a daemon that does not answer no longer holds an agent's reads and edits.
`av uninstall` takes out what `av init` added, `av init --for opencode` connects OpenCode, and
`av constitution` keeps a repository's rules in every pack, right after the task. **In 0.0.5:**
two security fixes. A daemon without `AV_TOKEN` refuses requests a web page on
another site could send (a `Host` that is an unknown dotted name, a foreign `Origin`); a client
that reaches it by such a name needs `AV_TOKEN` or `AV_ALLOWED_HOSTS`. A backup remote's
credentials stay out of logs, stored errors and answers. **In 0.0.4**, the first release from
this repository: agents can correct a stored record (`av record --supersedes`), packs say when a
record comes from reverted, abandoned or open work, `av dream` and `av verdict` give records a
second look, and `av init --for antigravity` connects Google's Antigravity CLI
([changelog](CHANGELOG.md)).

## Learn more

- **[Reference](docs/reference.md)**: every command, configuration, the Docker stack, design,
  architecture and the full measurements.
- [A note in memory tries to steer agents: what to do](docs/poisoned-note.md)
- [Changelog](CHANGELOG.md) · [Contributing](CONTRIBUTING.md) · [Benchmarks](bench/README.md)
- The CLI is `margincode`, with the short alias `av`.

**Privacy.** Your repositories, tasks, records, and context packs stay on your own machine in the local daemon (`127.0.0.1:7420` by default) and its PostgreSQL database; Margincode collects no telemetry. The installer (`scripts/install.sh`) only queries GitHub Releases for `margincode-dev/open-margincode` to download the release archive and its `.sha256` checksum. `npx margincode@latest install` downloads only that archive and its checksum, for the release of its own version. If you run `av login` against a remote daemon, `av` saves an access token for that daemon in `~/.margincode/credentials.json`.

**How it was built.** Margincode is vibe-coded: AI coding agents (mostly Claude Code) wrote almost all
of the code, tests and docs, with one human steering and reviewing. It has not had an outside
security audit. What is checked: fmt, clippy with warnings as errors and the whole test suite pass
before every pull request, a scale benchmark runs every night against a release build, and
release 0.0.5 shipped two security fixes. Some of the design borrows ideas from Anthropic's
public article [Redesigning source control](https://www.anthropic.com/research/redesigning-source-control).
Margincode is an independent project, **not affiliated with or endorsed by Anthropic**.

**Editions.** This repository is the free Community edition ([MIT](LICENSE)). It works with any
number of agents, with no seat limit. A hosted Commercial edition, **Margincode Cloud**, opens by
invitation on 1 January 2027: [cloud.margincode.dev](https://cloud.margincode.dev).
