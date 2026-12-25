<div align="center">

<img src="site/favicon.svg" width="64" height="64" alt="">

# Margincode

### Shared memory for every coding agent you use.

What Claude Code finds out today, Codex starts with tomorrow:<br>
what was decided, and what was tried and **didn't work**.

</div>

```bash
npx margincode@latest install     # in your repository, then restart your agent
```

<div align="center">

Free and open source (MIT). No account, no Docker, no telemetry: the memory stays on your machine.

**Claude Code** · **Codex** · **Cursor** · **Gemini CLI** · **Grok Build** · **Antigravity** · **OpenCode** · any MCP client

<a href="https://open.margincode.dev/memory-demo"><img src="docs/img/hero.svg" width="860" alt="Claude Code records a dead end and a decision with av record. Codex's next session starts with both, in a brief of 523 tokens."></a>

<sub>A real run of <code>av</code> 0.0.14; a script types the agents' commands. <a href="https://open.margincode.dev/memory-demo">Step through it</a>.</sub>

[![Release](https://img.shields.io/github/v/release/margincode-dev/open-margincode?include_prereleases&color=ff6b4a)](https://github.com/margincode-dev/open-margincode/releases)
[![npm](https://img.shields.io/npm/v/margincode?color=ff6b4a)](https://www.npmjs.com/package/margincode)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

[Quick start](#quick-start) · [How it works](#how-it-works) · [Does it help?](#does-it-help) · [Compare](#how-it-compares) · [Docs](#docs)

</div>

| 30 of 30 | 39.9 % less | 7 % more |
|:-:|:-:|:-:|
| runs accepted with a **wrong note** in memory, once agents could correct it. 11 of 30 before that; 12 of 30 with the note in `NOTES.md`. | cost per accepted task than a flat `NOTES.md`, with **500 unrelated notes** beside the 10 that matter. Both solved every task. | is what **one agent alone** cost in our tracker run, against plain Claude Code. If you only ever run one agent, you may not need this. |

<div align="center"><sub>Measured on earlier versions (0.0.2 to 0.0.4), on small test repositories, with Claude Haiku and DeepSeek Flash. Sizes, limits and the runs we lost: <a href="#does-it-help">Does it help?</a></sub></div>

## Why

**Monday.** Claude Code spends an hour on a flaky network call. It tries a retry library, finds out
the library isn't installed in production, gets halfway through the real fix and runs out of context.

**Tuesday.** Codex picks up the job. Git shows it a diff and nothing else. It reaches for the same
retry library and burns the same hour.

**Tuesday, with Margincode.** Codex starts with a short brief: *"tried the retry library: not
installed in prod"*, the decision that replaced it, and where in the code each one belongs.

> Git remembers **what** changed. Margincode also remembers **why**, and **what didn't work**.

## Quick start

```bash
cd your-repo
npx margincode@latest install                              # Claude Code
npx margincode@latest install --for codex --for cursor     # or the agents you use
```

Then restart your agent and ask it: *what do you remember about this project?* Day one is not empty:
the memory starts with notes from your `CLAUDE.md`, `AGENTS.md`, Cursor rules and git history.

**What it changes on your machine.** Three programs in `~/.local/bin`, a local daemon on
`127.0.0.1:7420` with its own Postgres (data in `~/.margincode`), and av's entries in each agent's settings.
`av uninstall` takes those entries out again, and [the rest is a few deletes](docs/install.md#uninstall).

<details>
<summary><b>As a Claude Code plugin</b></summary>

```bash
claude plugin install margincode --marketplace margincode-dev/open-margincode   # Claude Code 2.1.275 or later
```

Before 2.1.275: `claude plugin marketplace add margincode-dev/open-margincode`, then
`claude plugin install margincode@margincode`. Then tell Claude: *"set up Margincode for this repo"*.

</details>

<details>
<summary><b>Without Node: shell script, Homebrew, Cargo, Docker</b></summary>

```bash
curl -fsSL https://open.margincode.dev/install.sh | sh     # no Node or Rust needed
brew tap margincode-dev/open-margincode https://github.com/margincode-dev/open-margincode && brew install margincode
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

The daemon runs in WSL (use the commands above there) or Docker Desktop. The `av` program alone, in
PowerShell:

```powershell
irm https://open.margincode.dev/install.ps1 | iex
```

Or with Scoop: `scoop bucket add margincode https://github.com/margincode-dev/open-margincode; scoop install margincode/margincode`.

</details>

<details>
<summary><b>Try it with no model and no API key</b></summary>

Once `av` is installed. Each takes a few seconds and stays out of your own repositories:

```bash
git clone --depth 1 https://github.com/margincode-dev/open-margincode && cd open-margincode
examples/relay/run.sh        # one agent hands a task to another
examples/wrong-note/run.sh   # a wrong note is corrected for the next agent
```

</details>

Versions, install folder and updating are in [docs/install.md](docs/install.md).

## How it works

1. **Agents leave notes in the margin.** One-line records (a decision, a dead end, a note) pinned
   to a file or a symbol, like `src/net.rs:fetch`. When that code changes, the note is marked.
2. **The next agent gets a brief, not a re-read.** At session start each agent receives a small
   pack built from those notes, cut to a token budget (800 tokens by default). It is
   deterministic: no model call, no extra spend.
3. **Memory stays right as it grows.** Agents correct a wrong note with `av record --supersedes`,
   and an optional *dream* pass gives old records a second look.

## What you get

| | |
|---|---|
| 🧠 **One memory across vendors** | Claude Code starts a job, Codex picks it up from the brief, Gemini reviews it. |
| 📌 **Notes anchored to code** | A record lives on `path` or `path:Symbol`, and shows up when any agent opens that file. |
| ✂️ **Token-budgeted briefs** | The context each agent gets is small, ranked and repeatable. |
| 📋 **One backlog for all agents** | Optional tasks, each in its own [jj](https://github.com/jj-vcs/jj) workspace; another agent reviews and merges. |
| 🔍 **Memory on pull requests** | `av pr-check` comments what memory says about the files a PR touches, dead ends first ([workflow](integrations/github/README.md#memory-on-any-pull-request-av-pr-check)). |
| 🛡️ **Guarded against bad notes** | A record that tries to steer other agents is held for a person ([what to do](docs/poisoned-note.md)). |
| 📦 **Your data, open format** | `av export` writes every record as [documented NDJSON](docs/record-format.md). `av import claude-mem` brings claude-mem notes in. |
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

Looking at projectmem, krimto, claude-mem or GitHub Copilot Memory? [This page](docs/compare.md) says
where each one is the better choice.

## Run a team of agents

Ask one agent session to lead: *"take the av backlog: start a subagent per task, monitor them,
review what comes back and keep going"*. Size backlog items as whole jobs with a definition of
done. Margincode keeps any agent from reviewing its own work. Merges land on Margincode's own
`main`; `av repo backup NAME --remote URL` pushes it to GitHub after every merge.

Sharing a daemon with your team? `av login https://ADDRESS` signs you in from the browser.

## Docs

- **[Reference](docs/reference.md)**: every command and setting, design, architecture and measurements
- [Install](docs/install.md) · [Agent integrations](integrations/README.md) · [Record format](docs/record-format.md)
- [Compared with other agent memory](docs/compare.md) · [Changelog](CHANGELOG.md)
- [Contributing](CONTRIBUTING.md) · [Security](SECURITY.md) · [Benchmarks](bench/README.md)

The CLI is `margincode`, with the short alias `av`.

## Privacy

Everything (repositories, tasks, records, briefs) stays in the local daemon on `127.0.0.1:7420`
and its Postgres. **No telemetry**: you can check it in the code, which has no address of ours to
report to. `av` calls the daemon you point it at, and the daemon calls only what you set up, such as
an embedding server or a git remote; built from source, it also downloads Postgres once. The
installers contact GitHub, for the archive and its checksum. Before that, npx gets the installer from npm's registry, and
`open.margincode.dev/install.sh` sends you to the script on GitHub. Margincode never sees your model keys.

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
