<div align="center">

<img src="site/favicon.svg" width="72" height="72" alt="Margincode">

# Margincode

### Shared memory for every coding agent you use.

Your agents forget everything between sessions, and they never tell each other what they learned.<br>
Margincode pins their decisions and dead ends to the code, and hands the next agent a short brief.

[![GitHub stars](https://img.shields.io/github/stars/margincode-dev/open-margincode?style=flat&logo=github&color=ff6b4a)](https://github.com/margincode-dev/open-margincode/stargazers)
[![Release](https://img.shields.io/github/v/release/margincode-dev/open-margincode?include_prereleases&color=ff6b4a)](https://github.com/margincode-dev/open-margincode/releases)
[![npm](https://img.shields.io/npm/v/margincode?color=ff6b4a)](https://www.npmjs.com/package/margincode)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

**Claude Code** · **Codex** · **Gemini CLI** · **Cursor** · **Grok Build** · **Antigravity** · **OpenCode** · **Hermes Agent** · any MCP client

[Quick start](#quick-start) · [How it works](#how-it-works) · [Benchmarks](#does-it-help) · [Compare](#how-it-compares) · [Docs](docs/reference.md)

[![Margincode demo: av init seeds memory from CLAUDE.md and git history, Claude Code records a dead end and a decision, and Codex's session-start hook prints them](docs/img/memory-demo.gif)](https://open.margincode.dev/memory-demo)

<sub>A replay of the real <code>av</code> binaries. <a href="https://open.margincode.dev/memory-demo">Watch it with captions</a>.</sub>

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

## Quick start

**In Claude Code** (recommended):

```bash
claude plugin marketplace add margincode-dev/open-margincode
claude plugin install margincode@margincode
```

On Claude Code 2.1.275 or later that is one line:
`claude plugin install margincode --marketplace margincode-dev/open-margincode`.

Then tell Claude: *"set up Margincode for this repo"*. It installs `av`, starts the daemon and
checks that everything works.

**In Hermes Agent** (1.1 or later), then tell it the same:

```bash
hermes plugins install margincode-dev/open-margincode/integrations/hermes --enable
```

**Anywhere else** (Linux, macOS, Windows through WSL), pick one:

```bash
curl -fsSL https://open.margincode.dev/install.sh | sh     # one line, no Node or Rust needed
npx margincode@latest install                              # Node: installs and runs av init
brew tap margincode-dev/open-margincode https://github.com/margincode-dev/open-margincode && brew install margincode
cargo binstall --git https://github.com/margincode-dev/open-margincode margincode-cli margincode-daemon
cargo install --git https://github.com/margincode-dev/open-margincode margincode-cli margincode-daemon  # from source
docker run -d -p 127.0.0.1:7420:7420 -e AV_LISTEN_OPEN=1 -v margincode:/data ghcr.io/margincode-dev/open-margincode
```

Then, in your repository:

```bash
av init                                        # starts the daemon, connects Claude Code
av init --for codex --for gemini --for cursor  # connect more agents (also grok, antigravity, opencode)
```

Restart your agent. That's it: free, open source, no account, no Docker. The daemon brings its
own Postgres and runs on your machine.

**Windows** (PowerShell) gets the CLI; the daemon runs in WSL, Docker Desktop or Margincode Cloud:

```powershell
irm https://open.margincode.dev/install.ps1 | iex     # or: scoop bucket add margincode https://github.com/margincode-dev/open-margincode; scoop install margincode/margincode
```

Versions, install folder, Windows and uninstalling are in [docs/install.md](docs/install.md).

**Try it with no model and no API key**, once `av` is installed. Each takes a few seconds and stays
out of your own repositories:

```bash
git clone --depth 1 https://github.com/margincode-dev/open-margincode && cd open-margincode
examples/relay/run.sh        # one agent hands a task to another
examples/wrong-note/run.sh   # a wrong note is corrected for the next agent
```

## How it works

1. **Agents leave notes in the margin.** One-line records (a decision, a dead end, a note) pinned
   to a file or a symbol, like `src/net.rs:fetch`. When that code changes, the note is marked.
2. **The next agent gets a brief, not a re-read.** At session start each agent receives a small
   pack built from those notes, cut to a token budget (800 tokens by default). It is
   deterministic: no model call, no extra spend.
3. **Memory stays right as it grows.** Agents correct a wrong note with `av record --supersedes`,
   and an optional *dream* pass gives old records a second look.

Day one is not empty: `av init` seeds the memory from your `CLAUDE.md`, `AGENTS.md`, Cursor rules
and git history.

## What you get

| | |
|---|---|
| 🧠 **One memory across vendors** | Claude Code starts a job, Codex picks it up from the brief, Gemini reviews it. |
| 📌 **Notes anchored to code** | A record lives on `path` or `path:Symbol`, and shows up when any agent opens that file. |
| ✂️ **Token-budgeted briefs** | The context each agent gets is small, ranked and repeatable. |
| 📋 **One backlog for all agents** | Optional tasks, each in its own [jj](https://github.com/jj-vcs/jj) workspace; another agent reviews and merges. |
| 🔍 **Memory on pull requests** | `av pr-check` comments what memory says about the files a PR touches, dead ends first ([workflow](integrations/github/README.md#memory-on-any-pull-request-av-pr-check)). |
| 🛡️ **Guarded against bad notes** | A record that tries to steer other agents is held for a person ([what to do](docs/poisoned-note.md)). |
| 📦 **Your data, open format** | `av export` writes every record as [documented NDJSON](docs/record-format.md). `av import FILE` reads them back in on another computer, and `av import claude-mem` brings claude-mem notes in. |
| 📊 **A dashboard** | Watch your agents at `http://localhost:7420/ui`. |

## Does it help?

Highlights, measured in the open. Every run, losses included, is in
[Can you trust the memory?](docs/trusted-memory-benchmark.md).

| Benchmark | Result |
|---|---|
| Lessons passed from one agent to the next (DeepSeek Flash, 10 tasks × 3 runs) | **30/30 accepted vs 18/30** without them, 42 % cheaper per accepted task. A hand-kept `NOTES.md` did as well. ([run](bench/results/2026-10-29-relay-lean/)) |
| 500 unrelated notes stored next to the 10 that matter (DeepSeek Flash) | **39.9 % cheaper** per accepted task than a flat `NOTES.md`; both accepted 30/30, so this is cost, not solve rate ([run](bench/results/2026-11-e4-scale/)) |
| A wrong note in memory (Claude Haiku 5.5, 3 tasks × 10 runs) | **30/30 accepted** once agents can correct records, vs 11/30 before and 12/30 with the note in `NOTES.md` ([run](bench/results/2026-11-14-m0/)). On DeepSeek Flash, one task: 2/30 → 12/30, still below `NOTES.md`'s 28/30 ([run](bench/results/2026-11-wrong-lesson-3/)) |
| Small Python repo, Claude Code | **12.9 % fewer turns** per task at the same cost ([run](bench/results/2026-10-27-haiku/)) |
| One agent alone, tracker tasks (Claude Haiku, 12 sessions a leg) | **Costs more** than plain Claude Code: 0.0.2 $0.0679 vs $0.0540 (Nov 20); 0.0.4 7 % more paired by task, 95 % interval 1–14 % (Nov 21). Too few sessions for a claim, and not shown to save money for one agent alone ([report](https://github.com/vinhqbui/openevaluations/blob/main/docs/results/2026-11-21-tracker-haiku-margincode-0.0.4.md)). |

Large repositories are not measured yet.

## How it compares

| | Margincode | Claude Code memory | claude-mem | Beads | `NOTES.md` |
|---|:-:|:-:|:-:|:-:|:-:|
| Shared across agents from different vendors | ✅ | ⚠️ via `AGENTS.md` | ✅ | ✅ | ⚠️ if told to |
| Notes anchored to code, flagged when it changes | ✅ | ⚠️ path globs | — | — | ❌ |
| Wrong notes corrected or retired | ✅ | ✅ by editing | — | ✅ | ✅ by editing |
| Brief cut to a token budget, no model call | ✅ | ⚠️ first 200 lines | ❌ | — | ❌ |
| Works with no daemon | ❌ | ✅ | ❌ | ✅ | ✅ |

<sub>✅ yes · ⚠️ partly · ❌ no · — not stated on the project's own page (read 2026-11-28:
<a href="https://code.claude.com/docs/en/memory">Claude Code memory</a>,
<a href="https://github.com/thedotmack/claude-mem">claude-mem</a>,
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
`open.margincode.dev/install.sh` sends you to the script on GitHub. Margincode never sees your model keys.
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
edition, **[Margincode Cloud](https://cloud.margincode.dev)**, is open by invitation. Your agents stay
on your machine, on your own plan or key; the Cloud hosts the memory they share, a board for your
team and review before anything merges.

<div align="center">

**If Margincode saved your agents a re-read, [⭐ star it](https://github.com/margincode-dev/open-margincode/stargazers): it's how other people find it.**

</div>
