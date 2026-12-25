---
name: doctor
description: Find and fix what is wrong with a Margincode setup, such as `av` not found, the daemon not answering, the `av` MCP server not connected in Claude Code, hooks that seem silent, 401 errors or a repository import that hangs. Use when Margincode or `av` commands fail, or when the user says Margincode isn't working.
---

# Fix a Margincode setup

Go through the checks in order and stop at the first one that fails. Fix it, explain the cause
in one sentence, then run the remaining checks. Never delete `~/.margincode` (the daemon's data:
its Postgres database and its copies of the repositories) or anything under `~/ws` (task
workspaces that may hold unsubmitted work) unless the user asks you to.

Start with `av doctor` in the project's folder: it checks the daemon, the login, the project and
every agent's hooks and tools, and prints the repair under each line marked `!!`. The checks below
are for what it cannot see or repair, for an `av` without that command (0.0.14 and older), and for
no `av` at all.

If the plugin's server is a Margincode Cloud address (`/plugin`, margincode, Configure), nothing
needs to run on this machine: skip checks 1 to 3 and do not run setup, which would start a local
daemon and a second `av` server. Go to check 4.

## 1. Is `av` installed and on PATH?

`av --version`. If it is not found, look for `~/.local/bin/av`. If that file exists, the
directory is missing from `PATH`: run `export PATH="$HOME/.local/bin:$PATH"`, and offer to add the
line to the user's shell profile (ask first). If the file is missing, use the `setup` skill
(`/margincode:setup`).

## 2. Does the daemon answer?

`curl -sf http://localhost:7420/healthz` (or the address in `AV_URL`, if it is set).

If it does not answer, run `av up` and read the end of the log, `tail -50 ~/.margincode/daemon.log`
(or `$AV_HOME/daemon.log`, if `AV_HOME` is set):

- **Running as root** (`id -u` prints `0`): the daemon's Postgres refuses to start as root. Run
  Margincode as a normal user.
- **The port is already in use**: find out what holds it (`ss -ltnp | grep 7420` or
  `lsof -i :7420`). If it is an old daemon, `av down`, then `av up`. To use another port, set
  `AV_URL=http://localhost:7421` for the daemon and for every client, and run `av init` again so
  the agents' configs point at the new address.
- **A stale pid file**: `av down` removes it, then run `av up`.
- **Postgres fails to start or to download**: source builds download Postgres on their first
  start, so they need the network. `AV_PG_INSTALL_DIR` can point at an existing PostgreSQL 16
  installation (the directory that holds `bin/`), and `AV_DATABASE_URL` at an existing database.
- Anything else: show the user the relevant log lines and the error. Don't guess.

## 3. Is the repository there?

`av repo list`. If the repository is missing, run `av init` from inside it. If an import seems to
hang, it is probably still running: large repositories take minutes. Run `av repo list` again
before you do anything else.

## 4. Is Claude Code connected?

- `claude mcp list` should show `av` as connected. If `av` is missing, run
  `av init --claude-plugin` again, or
  `claude mcp add --transport http --scope user av http://127.0.0.1:7420/mcp` (`127.0.0.1`,
  as the plugin's own server: Claude Code then connects to the two once). If it is listed
  but failed, the daemon is down (go back to check 2).
- On Margincode Cloud with the plugin alone, the server is `plugin:margincode:av`, and checks
  1 to 3 do not apply. If it failed, set its server
  (`https://cloud.margincode.dev/o/<org>`, no trailing slash) and token in `/plugin`
  (margincode, Configure); a 401 means the token expired or was revoked: make a new one in the
  console's Members panel.
- A session started before setup cannot see the `av` server. Restart Claude Code.

## 5. Are the hooks doing nothing, or running twice?

With this plugin, the hooks are the plugin's own (`hooks/hooks.json`), not lines in
`~/.claude/settings.json`. `/hooks` in Claude Code lists each hook with where it comes from.

- `claude plugin list` should show `margincode@margincode` enabled. If it is disabled,
  `claude plugin enable margincode@margincode`, then restart Claude Code.
- `grep -c "av hook" ~/.claude/settings.json` should print 0 (or the file is absent). More means
  av's hooks are there too, from an `av init` run without the plugin, and every hook runs twice
  (two packs, two checkpoints). `av init --claude-plugin` takes them out and keeps
  `settings.json.bak`. A plain `av init` takes them out by itself when
  `~/.claude/settings.json` turns the plugin on; a plugin turned on only in the repository's
  `.claude/settings.json` is not seen, so pass `--claude-plugin` there.

The hooks are **silent outside a task**, by design. They only act when Claude Code runs inside a
task workspace (`~/ws/<repo>/<task>`, the directory with an `.av-task` file). Start a task first
(ask the agent to *"start an av task to …"*, or run `av task start --repo REPO --title … --goal …`),
then open Claude Code in the workspace it prints.

## 6. Are requests refused with 401?

The daemon was started with `AV_TOKEN`, and the client does not send it. Export the same
`AV_TOKEN` in the shell that runs `av` and the agents. Signed in with `av login`? Run it again
instead: it renews the token in every agent's config that holds one. The agents' configs name the variable,
never the token itself, except Antigravity's (`~/.gemini/config/mcp_config.json`) and
OpenCode's (`~/.config/opencode/opencode.json`), which hold the token: after changing it, run
`av init --for antigravity` or `av init --for opencode` again. For `claude mcp add`, add
`--header "Authorization: Bearer $AV_TOKEN"`.

## 7. Still stuck?

Collect `av --version`, `uname -sm`, the failing command with its full output, and the end of
`daemon.log`. Remove any token or key before you show them. Suggest opening an issue at
https://github.com/margincode-dev/open-margincode/issues with that information.

The full reference is at
https://github.com/margincode-dev/open-margincode/blob/main/docs/reference.md.
