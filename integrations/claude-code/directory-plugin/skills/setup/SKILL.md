---
name: setup
description: Set up Margincode, shared memory for coding agents, in the current git repository, or find out why it does not work. Use when the user asks to set up, connect, check or repair Margincode or `av`, or wants their coding agents to remember decisions and dead ends between sessions.
---

# Set up Margincode

This plugin holds instructions only. The memory itself is a separate program, `av`, which the user
installs. Do not download or install it for them.

## 1. Check

- `git rev-parse --show-toplevel` must succeed: Margincode adds the repository of the current
  directory. If it fails, ask the user which repository to set up.
- `av --version` tells whether the program is installed. If it is, go to step 3.
- Linux or macOS. The background program has no Windows build: on Windows, ask the user to open
  Claude Code inside WSL.
- `id -u` must not print `0`: Margincode's own Postgres refuses to run as root.

## 2. If `av` is not installed

Ask the user to install it themselves: the one-line command is under "Quick start" at
https://github.com/margincode-dev/open-margincode#quick-start, to run in their own terminal, in the
project's folder. Tell them what is in step 3 first, because that command makes the same changes.
When they are done, go to step 4.

## 3. If `av` is installed, but this repository is not connected

`av doctor` says whether it is. Before you connect it, tell the user what `av init` changes, and
go on only when they agree:

- It starts a program in the background on this computer, at http://localhost:7420, with its data in
  the folder `.margincode` in their home folder. Tasks, if they use them, get their own copies of the
  code in the folder `ws` there. It needs no account and sends no telemetry.
- It adds this repository to Margincode, which keeps its own copy. The files here stay as they are.
- It adds the `av` MCP server to Claude Code, and hooks to Claude Code's user settings, for every
  project. It keeps the settings as they were before as `settings.json.bak`. The hooks show Claude
  the notes when a session starts and when a file is opened, and ask for a note when Claude stops.
  The plugin's README lists all they do.

Then, in the repository:

```bash
av init
```

A large repository takes a while to import; the command waits for it.

## 4. Check that it works

`av doctor` prints a line for each part, with the repair under each line marked `!!`.

If `av` is not found right after the install, ask the user to open a new terminal and start Claude
Code there.

## 5. Tell the user what comes next

1. Restart Claude Code in this folder, so that it reads the new server and hooks.
2. Then work as usual, and ask: "what do you remember about this project?"
3. The notes are also at http://localhost:7420/ui
4. `av init --for codex` connects another agent to the same memory; `av init --help` names the others.
5. `av uninstall` takes out what `av init` added to the agents' settings. `av down` stops the program.
   Removing this plugin does neither.

## If something fails

Run `av doctor` and follow the repair it prints. If the program does not answer, run `av up`, and
show the user the error it prints. Never delete Margincode's data folder: it holds the user's notes.
For help, the user can open an issue at https://github.com/margincode-dev/open-margincode/issues or
write to hello@margincode.dev.
