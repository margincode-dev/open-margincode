---
name: setup
description: Install Margincode, shared memory for coding agents, and connect it to Cursor and the current git repository. Use when the user asks to set up, install or try Margincode or `av`, or wants their coding agents to remember decisions and dead ends between sessions.
---

# Set up Margincode

Run the commands yourself, one step at a time, and say in one line what each does. If a step
fails, stop, show the error and go to "If something fails".

## 1. Check

- `git rev-parse --show-toplevel` must succeed: Margincode adds the repository of the current
  directory. If it fails, ask the user which repository to set up.
- Linux or macOS. Margincode's background program has no Windows build: on Windows, ask the user to
  open the project from WSL in Cursor, and run every command there.
- `id -u` must not print `0`: Margincode's own Postgres refuses to run as root.

## 2. Say what will change, and ask

Tell the user this, and go on only when they agree:

- It contacts npm and GitHub, downloads `margincode`, `av` and `margincode-daemon` from the
  project's GitHub release, checks their SHA-256 and puts them in `~/.local/bin`. If that folder is not
  on `PATH`, it adds it in the shell's start-up file.
- It starts a program in the background on this computer, at `http://localhost:7420`, with its
  data in `~/.margincode`. Tasks get their own copy of the code under `~/ws`. It needs
  no account and sends no telemetry.
- It adds this repository to Margincode, which keeps its own copy. The files here stay as they are.
- It adds the `av` MCP server to `~/.cursor/mcp.json` and four hooks to `~/.cursor/hooks.json`,
  and keeps each file as it was before as `*.bak`.

## 3. Install

If `av --version` already works:

```bash
av init --for cursor
```

Otherwise:

```bash
npx --yes margincode@latest install --for cursor
```

Without Node, this installs the same files; then run `av init --for cursor`:

```bash
curl -fsSL https://raw.githubusercontent.com/margincode-dev/open-margincode/main/scripts/install.sh | sh
```

A large repository takes a while to import; the command waits for it.

## 4. Check that it works

`av doctor` prints a line for each part, with the repair under each line marked `!!`. If `av` is
not found, use its full path from step 2.

## 5. Tell the user what comes next

1. Restart Cursor, so that it reads the new server and hooks. If `av` is off in Cursor's MCP
   settings, turn it on. For the `cursor-agent` command, run `cursor-agent mcp enable av` once.
2. Then work as usual. The agent notes what it decided and what did not work, and the next
   session here starts from those notes.
3. See the notes and the work at `http://localhost:7420/ui`.
4. Other agents can share the same memory: `av init --for claude --for codex`.
5. To undo the changes to Cursor: `av uninstall --for cursor`. To stop the program: `av down`.

## If something fails

Run `av doctor` and follow the repair it prints. If the program does not answer, run `av up` and
read the end of `~/.margincode/daemon.log`. Never delete `~/.margincode` or `~/ws`: they hold the
user's notes and work. For help, the user can open an issue at
https://github.com/margincode-dev/open-margincode/issues or write to hello@margincode.dev.
