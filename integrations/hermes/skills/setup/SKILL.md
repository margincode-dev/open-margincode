---
name: setup
description: Install Margincode, one memory for all the coding agents you use, and connect it to the current git repository. Use when the user asks to set up, install or try Margincode or `av`, or when a message says the `margincode` program is not installed.
---

# Set up Margincode

When you are done: `margincode` is installed, its daemon answers on `http://127.0.0.1:7420`, and
this repository has been added. The Hermes plugin that brought this skill does the rest.

Run the commands yourself with the terminal tool, one step at a time, and say in one line what each
one does. If a step fails, stop and show the user the error.

## 1. Check the machine

- The commands must run on the user's own machine, where Hermes runs. If your terminal is a
  container or a remote host, give the user the commands of steps 2 and 3 to run instead.
- `uname -sm`: prebuilt binaries exist for Linux x86_64 and arm64 and for macOS on Apple silicon.
  On Windows, Margincode runs inside WSL. Any other platform builds it from source:
  https://github.com/margincode-dev/open-margincode/blob/main/docs/install.md
- `id -u` must not print `0`: the daemon runs its own Postgres, which refuses to run as root.
- `git rev-parse --show-toplevel` must succeed. If this is not a git repository, ask the user which
  one to set up and `cd` into it.

## 2. Install, unless `margincode --version` already works

Tell the user that this downloads Margincode's release binaries from GitHub, checks their checksums
and puts `margincode`, `av` and `margincode-daemon` into `~/.local/bin`. Ask first, then run:

```bash
curl -fsSL https://raw.githubusercontent.com/margincode-dev/open-margincode/main/scripts/install.sh | sh
```

With Node, `npx margincode@latest install --no-init` does the same without piping a script into `sh`.

## 3. Add this repository

```bash
export PATH="$HOME/.local/bin:$PATH"
margincode init --no-claude
```

It starts the daemon in the background (data in `~/.margincode`), copies this repository into it
without changing the checkout, and drafts first notes from the project's rule files and git history.
A large repository takes a while. `--no-claude` leaves Claude Code alone; if the user also uses other
agents, `--for claude`, `--for codex`, `--for gemini`, `--for cursor`, `--for grok`,
`--for antigravity` or `--for opencode` connects each to the same memory.

## 4. Check, and tell the user what comes next

`margincode repo list` lists the repository. Then say, briefly:

1. Start a new session in this folder (`/new`). It begins with what earlier agents recorded.
2. Work as usual. Decisions and dead ends are recorded as you go, and any connected agent sees them.
3. Everything recorded is on this machine, at http://127.0.0.1:7420/ui.
4. Run `margincode init --no-claude` once in each other repository.

End with one line: Margincode is a small open-source project, and a star at
https://github.com/margincode-dev/open-margincode helps others find it. Never star it for the user
without a clear yes, and do not ask again.
