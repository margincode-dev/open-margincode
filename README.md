<div align="center">

<img src="site/favicon.svg" width="72" height="72" alt="Margincode">

# Margincode

### One memory for all your coding agents.

Your agents forget everything between sessions, and they never tell each other what they learned.<br>
Margincode pins their decisions and dead ends to the code, and hands the next agent a short brief.

[![GitHub stars](https://img.shields.io/github/stars/margincode-dev/open-margincode?style=flat&logo=github&color=ff6b4a)](https://github.com/margincode-dev/open-margincode/stargazers)
[![Release](https://img.shields.io/github/v/release/margincode-dev/open-margincode?include_prereleases&color=ff6b4a)](https://github.com/margincode-dev/open-margincode/releases)
[![npm](https://img.shields.io/npm/v/margincode?color=ff6b4a)](https://www.npmjs.com/package/margincode)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

**Claude Code** · **Codex** · **Gemini CLI** · **Cursor** · **Grok Build** · **Antigravity** · **OpenCode** · **Hermes Agent** · any MCP client

[Quick start](#quick-start) · [How it works](#how-it-works) · [Benchmarks](#does-it-help) · [Compare](#how-it-compares) · [Docs](docs/reference.md)

[![Margincode demo: av init seeds memory from CLAUDE.md and git history, Claude Code records a dead end and a decision, and Codex's session-start hook prints them](docs/img/memory-demo.gif)](https://open.margincode.dev/memory-demo)

<sub>A replay of the real <code>av</code> binaries; a script types the agents' commands. <a href="https://open.margincode.dev/memory-demo">Watch it with captions</a>.</sub>

</div>

## The problem

Picture this.

**Monday.** Claude Code spends an hour on a flaky network call. It tries a retry library, finds
out the library isn't installed in production, finds the real fix, gets halfway, and runs out of
context.

**Tuesday.** Codex picks up the job. Git shows it a diff and nothing else. It reads the whole repo
again, reaches for the same retry library, hits the same wall, and burns the same hour.

**Tuesday, with Margincode.** Codex opens the task and gets a one-page brief: the goal, what's done,
*"tried the retry library: not installed in prod, don't"*, and the three files that matter. It
starts where Claude stopped.

> Git remembers **what** changed. Margincode also remembers **why**, and **what didn't work**.

## Why not just a `NOTES.md`?

For one agent on a small project, use the file: it is simpler, people can review it in git, and in
[our tests](#does-it-help) it solved more tasks. Margincode is for several agents and many notes. It does what a
file does not:

- **Each note is tied to the code**, and marked once a change to that code is committed and a new session starts.
  Our one test of the mark was too easy to show whether it helps.
- **The brief is cut to a token budget**, so it stays short as the notes pile up.
- **Dead ends show up on the pull request.** `av pr-check` comments what the memory says about the files a change touches.
  You run it, or a CI job that can reach your daemon. The sample job skips pull requests from forks, and
  public repositories until you allow it, because the comment shows your notes.
- **Agents are warned** when another one is changing the same function.

## Quick start

In your repository:

```bash
npx margincode@latest install
```

That connects Claude Code or, on a computer without it, the agents it finds. If you use Claude Code
and others, name each one at the end of the line:
`--for claude --for cursor --for codex`.

On Windows, run it in a [WSL](https://learn.microsoft.com/windows/wsl/install) terminal, and your agent there too
([other ways](docs/install.md#windows)).

Then restart your agent and ask it: *what do you remember about this project?* Day one is not empty: the
memory starts with notes from your `CLAUDE.md`, `AGENTS.md`, Cursor rules and git history. To look yourself:
`av search retry`, or the dashboard at `http://localhost:7420/ui`.

**New here?** [Tell us how your first week goes](https://github.com/margincode-dev/open-margincode/discussions/314): the first ten people get an answer within a day.

Free, open source, no account, no Docker. **What it puts on your machine:** three programs in
`~/.local/bin`, a daemon on `127.0.0.1:7420` with its own Postgres (data in `~/.margincode`), and av's entries
in each agent's settings. `av uninstall` takes those entries out again, and
[the rest is a few deletes](docs/install.md#uninstall).

**Before you install:** the notes are in that database, not in git, so a teammate sees them only on a daemon you
share. The programs are not signed and nobody outside has audited them. The daemon asks for no password unless you
set `AV_TOKEN`: without one, any program on your computer can read and change the notes
([every file and address](docs/what-it-does-on-your-computer.md)).

<details>
<summary><b>As a Claude Code or Hermes Agent plugin</b></summary>

```bash
claude plugin install margincode --marketplace margincode-dev/open-margincode   # Claude Code 2.1.275 or later
hermes plugins install margincode-dev/open-margincode/integrations/hermes --enable   # Hermes Agent 1.1 or later
```

Before Claude Code 2.1.275: `claude plugin marketplace add margincode-dev/open-margincode`, then
`claude plugin install margincode@margincode`. Then tell the agent: *"set up Margincode for this repo"*.

</details>

<details>
<summary><b>Without Node: shell script, Homebrew, Cargo, Docker</b></summary>

```bash
curl -fsSL https://open.margincode.dev/install.sh | sh     # no Node or Rust needed
brew tap margincode-dev/open-margincode https://github.com/margincode-dev/open-margincode && brew trust margincode-dev/open-margincode && brew install margincode
cargo binstall --git https://github.com/margincode-dev/open-margincode margincode-cli margincode-daemon
cargo install --git https://github.com/margincode-dev/open-margincode margincode-cli margincode-daemon  # from source
docker run -d -p 127.0.0.1:7420:7420 -e AV_LISTEN_OPEN=1 -v margincode:/data ghcr.io/margincode-dev/open-margincode
```

Then, in your repository:

```bash
av init                                        # starts the daemon, connects Claude Code
av init --for codex --for gemini --for cursor  # more agents (also grok, antigravity, opencode)
```

</details>

<details>
<summary><b>Windows</b></summary>

Use [WSL](https://learn.microsoft.com/windows/wsl/install) (Linux inside Windows), and run your agent there too.
In a WSL terminal:

```bash
curl -fsSL https://open.margincode.dev/install.sh | sh
```

Then, in your repository, `av init`. There is also a native Windows program, without the daemon:
[docs/install.md](docs/install.md#windows).

</details>

Versions, install folder and uninstalling are in [docs/install.md](docs/install.md).

**See it work with no model and no API key**, once `av` is installed. Each takes a few seconds in a daemon of
its own and cleans up after itself:

```bash
git clone --depth 1 https://github.com/margincode-dev/open-margincode && cd open-margincode
examples/relay/run.sh        # one agent hands a task to another
examples/wrong-note/run.sh   # a wrong note is corrected for the next agent
```

## How it works

1. **Agents leave notes in the margin.** One-line records (a decision, a dead end, a note) pinned
   to a file or a symbol, like `src/net.rs:fetch`. When that code changes, the note is marked.
2. **The next agent gets a brief, not a re-read.** At session start each agent receives a small
   pack built from those notes, cut to a token budget (800 tokens by default, up to about 3,000 when a session starts with no task). It is
   deterministic: no model call, no extra spend.
3. **A wrong note can be replaced.** Agents correct one with `av record --supersedes`,
   and an optional *dream* pass gives old records a second look.

## What you get

| | |
|---|---|
| 🧠 **One memory across vendors** | Claude Code starts a job, Codex picks it up from the brief, Gemini reviews it. |
| 📌 **Notes anchored to code** | A record lives on `path` or `path:Symbol`, and shows up when any agent opens that file. |
| ✂️ **Token-budgeted briefs** | The context each agent gets is small, ranked and repeatable. |
| 📋 **One backlog for all agents** | Optional tasks, each in its own [jj](https://github.com/jj-vcs/jj) workspace; another agent reviews and merges. |
| 🔍 **Memory on pull requests** | `av pr-check` comments what memory says about the files a PR touches, dead ends first ([workflow](integrations/github/README.md#memory-on-any-pull-request-av-pr-check)). |
| 🛡️ **Screened for bad notes** | A record that looks like an order to other agents is held for a person. It is a screen, not a guarantee: a false note that sounds plausible passes, and an agent with a shell can release a held one ([what to do](docs/poisoned-note.md)). |
| 📦 **Your data, open format** | `av export` writes every record as [documented NDJSON](docs/record-format.md). `av import FILE` reads them back in on another computer, and `av import claude-mem` brings claude-mem notes in. |
| 📊 **A dashboard** | Watch your agents at `http://localhost:7420/ui`. |

## Does it help?

Highlights, measured in the open. Every run that tests the memory, losses included, is in
[Can you trust the memory?](docs/trusted-memory-benchmark.md).

**Agents' own notes helped in one test of two, and a plain `NOTES.md` solved more in both.** On 27 December 2026 one agent did a task and wrote
notes; a new agent then did a related task. We ran this twice, on different tasks. Tasks solved:

| | No notes | Margincode | Same notes in `NOTES.md` |
|---|:-:|:-:|:-:|
| First test, Claude Haiku 5.5 | 27 of 50 | 32 | 36 |
| First test, Claude Sonnet 5.5 | 26 of 50 | 34 | **44** |
| Second test, Claude Haiku 5.5 | 9 of 80 | 26 | **40** |
| Second test, Claude Sonnet 5.5 | 5 of 50 | 31 | **40** |

Bold: `NOTES.md` beat Margincode by more than chance when we count every run; counted by task, ten in each test, it
could still be chance.

The first test did not show that Margincode helps: its lead over no notes could be chance. We then changed the line
Margincode puts above the notes and tried ten new tasks. There it clearly beat no notes on both models. That line is
in release 0.0.17. We did not test old against new, so we can't say it made the difference.

These are small tasks in one small library, written so that an earlier note matters. They don't show how often real work
is like that. In the second test most lessons were house rules nobody could see in the code, and a solved task cost
Haiku $0.043 with Margincode, $0.042 with no notes and $0.029 with `NOTES.md`. Runs: [first](bench/results/2026-12-27-own-notes/), [second](bench/results/2026-12-27-own-notes-2/).

In the runs below, we wrote the notes ourselves. The last row tests the warning between agents, not notes.

| Benchmark | Result |
|---|---|
| Lessons passed from one agent to the next (DeepSeek Flash, 10 tasks × 3 runs) | **30/30 accepted vs 18/30** without them, and 42 % cheaper per accepted task than without them. A hand-kept `NOTES.md` did as well. ([run](bench/results/2026-10-29-relay-lean/)) |
| 500 unrelated notes stored next to the 10 that matter (DeepSeek Flash) | **39.9 % cheaper** per accepted task than a flat `NOTES.md`; both accepted 30/30, so this is cost, not solve rate ([run](bench/results/2026-11-e4-scale/)). In a replay of that build, the right note reached the agent in full in 1 task of 10. We changed the ranking, and the same replay gave 10 of 10, 8 of them in the first brief ([replay](bench/results/2026-11-first-pack/)); the cost was not measured again |
| A wrong note in memory (Claude Haiku 5.5, 3 tasks × 10 runs) | **30/30 accepted** with the build that lets agents correct records, vs 11/30 before and 12/30 with the note in `NOTES.md`. With no notes at all it was 30/30 too, so the harm is gone and nothing is gained. In 15 of those 30 runs no agent corrected the note, so this does not show that correcting is what helped ([run](bench/results/2026-11-14-m0/)). On DeepSeek Flash, one task: 2/30 → 12/30, still below `NOTES.md`'s 28/30 ([run](bench/results/2026-11-wrong-lesson-3/)) |
| Small Python repo, Claude Code (Haiku, 4 tasks, 40 sessions a side) | **12.9 % fewer turns** per task at the same cost, with 5.9 % more tokens ([run](bench/results/2026-10-27-haiku/)) |
| One agent alone, tracker tasks (Claude Haiku, 12 sessions a leg) | **Costs more** than plain Claude Code: 0.0.2 $0.0679 vs $0.0540 (Nov 20); 0.0.4 7 % more paired by task, 95 % interval 1–14 % (Nov 21). Too few sessions for a claim, and not shown to save money for one agent alone ([report](https://github.com/vinhqbui/openevaluations/blob/main/docs/results/2026-11-21-tracker-haiku-margincode-0.0.4.md)). |
| Two agents change one function at once (Claude Sonnet, 36 small projects picked to clash, no repair allowed) | **16 of 36** pairs merged and passed the tests, vs **1 of 36** with plain git worktrees. 20 still clashed. A script ran the agents, not Claude Code ([run](bench/results/2026-12-30-same-function/)) |

Large repositories are not measured yet.

## How it compares

| | Margincode | Claude Code memory | claude-mem | Beads | `NOTES.md` |
|---|:-:|:-:|:-:|:-:|:-:|
| Shared across agents from different vendors | ✅ | ⚠️ via `AGENTS.md` | ✅ in search; at the start, its own | ✅ | ⚠️ if told to |
| Notes anchored to code, flagged when it changes | ✅ | ⚠️ path globs | ⚠️ by file; by line off by default | — | ❌ |
| Wrong notes corrected or retired | ✅ | ✅ by editing | ⚠️ by deleting; replacing off by default | ✅ | ✅ by editing |
| Brief at the start cut to a token budget, no model call | ✅ | ⚠️ first 200 lines | ⚠️ newest 50 notes | — | ❌ |
| Works with no daemon | ❌ | ✅ | ❌ | ✅ | ✅ |

<sub>✅ yes · ⚠️ partly · ❌ no · — not stated on the project's own page (read 2026-11-28:
<a href="https://code.claude.com/docs/en/memory">Claude Code memory</a>,
<a href="https://github.com/thedotmack/claude-mem">claude-mem</a>, read again on 2026-12-31 with its
<a href="https://docs.claude-mem.ai/file-read-gate#line-anchors">line anchors</a>,
<a href="https://docs.claude-mem.ai/configuration">settings</a> and
<a href="https://github.com/thedotmack/claude-mem/pull/2925">delete button</a>,
<a href="https://github.com/gastownhall/beads">Beads</a>). The full table, with Entire, is in the
<a href="docs/reference.md#how-it-compares-full-table">reference</a>.</sub>

## Run a team of agents

Ask one agent session to lead: *"take the av backlog: start a subagent per task, monitor them,
review what comes back and keep going"*. Size backlog items as whole jobs with a definition of
done. Margincode keeps any agent from reviewing its own work. Merges land on Margincode's own
`main`; `av repo backup NAME --remote URL` pushes it to GitHub after every merge.

Sharing a daemon with your team? `av login https://ADDRESS` signs you in from the browser.

## Docs

- **[Reference](docs/reference.md)**: every command and setting, design, architecture and measurements
- [Install](docs/install.md) · [Agent integrations](integrations/README.md) · [Record format](docs/record-format.md)
- [Changelog](CHANGELOG.md)
- [Contributing](CONTRIBUTING.md) · [Security](SECURITY.md) · [Benchmarks](bench/README.md)

The CLI is `margincode`, with the short alias `av`.

## Privacy

Everything (repositories, tasks, records, briefs) stays in the local daemon on `127.0.0.1:7420`
and its Postgres, unless you connect a project to a server elsewhere (`av login`, `av start`,
`av send`): then its notes go there, its code if you send it, and what the page below lists. **No telemetry.** The installers contact GitHub, for the
archive and its checksum. Before that, npx gets the installer from npm's registry, and
`open.margincode.dev/install.sh` sends you to the script on GitHub. This edition never sees your model keys.
Every file it changes, every address it contacts and how to check both:
[What Margincode does on your computer](docs/what-it-does-on-your-computer.md).

## About

Margincode is built mostly by AI coding agents, with one human steering and reviewing. Every pull
request passes fmt, clippy with warnings as errors and the full test suite, and a scale benchmark
runs nightly. It has not had an outside security audit. Some of the design borrows from
Anthropic's article [Redesigning source control](https://www.anthropic.com/research/redesigning-source-control);
Margincode is independent and **not affiliated with or endorsed by Anthropic**.

*σχόλιον: a note written in the margin of a manuscript.*

This repository is the free Community edition ([MIT](LICENSE)), with no seat limit. A hosted
edition, **[Margincode Cloud](https://cloud.margincode.dev)**, is open by invitation from
1 January 2027. Your agents stay on your machine, on your own plan or key; the Cloud hosts the
memory they share, a board for your team and review before anything merges.

<div align="center">

**If Margincode saved your agents a re-read, [⭐ star it](https://github.com/margincode-dev/open-margincode/stargazers): it's how other people find it.**

</div>
