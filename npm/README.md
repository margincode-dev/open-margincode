<div align="center">

<img src="https://raw.githubusercontent.com/margincode-dev/open-margincode/main/site/favicon.svg" width="64" height="64" alt="Margincode">

# Margincode

**Shared memory for every coding agent you use.**

Your agents forget everything between sessions, and they never tell each other what they learned.
Margincode pins their decisions and dead ends to the code, and hands the next agent a short brief.

Claude Code · Codex · Gemini CLI · Cursor · Grok Build · Antigravity · OpenCode · Hermes Agent · any MCP client

[GitHub](https://github.com/margincode-dev/open-margincode) · [Demo replay](https://open.margincode.dev/memory-demo) · [Docs](https://github.com/margincode-dev/open-margincode/blob/main/docs/reference.md)

</div>

![Margincode demo: av init seeds memory from CLAUDE.md and git history, Claude Code records a dead end and a decision, and Codex's session-start hook prints them](https://raw.githubusercontent.com/margincode-dev/open-margincode/main/docs/img/memory-demo.gif)

## Install

```bash
cd your-repo
npx margincode@latest install                    # installs av and connects Claude Code, or the agents you have without it
npx margincode@latest install --for claude --for codex --for cursor   # connect several agents
```

On Windows, run it in a [WSL](https://learn.microsoft.com/windows/wsl/install) terminal, and your agent there too.

Restart your agent. Free, open source (MIT), no account, no Docker, no telemetry:
[what Margincode does on your computer](https://github.com/margincode-dev/open-margincode/blob/main/docs/what-it-does-on-your-computer.md).

**New here?** [Tell us how your first week goes](https://github.com/margincode-dev/open-margincode/discussions): the first ten people get an answer within a day.

## What it does

- **Notes in the margin.** Agents leave one-line records (decisions, dead ends) pinned to a file or
  symbol. When any agent opens that code later, the note comes with it.
- **A brief instead of a re-read.** Each session starts with a small pack cut to a token budget,
  built without a model call.
- **Memory that stays right.** Wrong notes get corrected (`av record --supersedes`), and
  `av init` seeds day one from `CLAUDE.md`, `AGENTS.md`, Cursor rules and git history.

In our benchmark, passing one agent's lessons to the next got **30 of 30 runs accepted instead of
18** on DeepSeek Flash; a hand-kept `NOTES.md` did as well ([every run, losses included](https://github.com/margincode-dev/open-margincode/blob/main/docs/trusted-memory-benchmark.md)).

## What this package does

It downloads `margincode`, `av` and `margincode-daemon` from the GitHub release matching this
package's version, checks the archive's SHA-256, copies the binaries into `~/.local/bin`, and runs
`av init` when you are in a git repository. Same binaries as `scripts/install.sh`. No dependencies
and no install script. It contacts `github.com`, which hands the two downloads to
`release-assets.githubusercontent.com`, and nothing else; npm itself fetches this package from
`registry.npmjs.org`.

| Option | |
|---|---|
| `--for AGENT` | Connect an agent (repeatable): `claude`, `codex`, `gemini`, `cursor`, `grok`, `antigravity`, `opencode` |
| `--dir PATH` | Install directory (or `MARGINCODE_INSTALL_DIR`) |
| `--version TAG` | A specific release, such as `release/0.0.20` (or `MARGINCODE_VERSION`) |
| `--no-init` | Install the binaries only |

`npx --yes margincode@latest start URL CODE`, with the address and the code of the line a Margincode
board gives you, installs the same way and then signs in, sends the project you are in (it shows
what, and asks first), connects your agent and starts it. Its options are those of `av start`.

**Platforms:** Linux x86_64 and arm64 (Ubuntu 22.04, Debian 12, Amazon Linux 2023 and newer), macOS
on Apple silicon and Intel, Windows x64 and Arm (the command only, into `%LOCALAPPDATA%\margincode\bin`; the server runs in WSL or Docker). Needs
Node 18.17+ and `tar`. Keep `@latest`, or npx may run an older installed copy.

More: [install guide](https://github.com/margincode-dev/open-margincode/blob/main/docs/install.md) ·
[⭐ star on GitHub](https://github.com/margincode-dev/open-margincode)
