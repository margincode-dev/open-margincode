# Integrations

How each agent CLI, and GitHub, connects to a Margincode daemon, and against which release of each
agent CLI the wiring was last checked. `av init --for <agent>` writes an agent's config
(`crates/margincode-cli/src/agents.rs`); the details of every command are in
[docs/reference.md](../docs/reference.md#agent-integrations), and what was and was not checked is in
each folder's README.

## Agent CLIs

| Agent | `av init` | Config file | MCP entry | Hooks av installs | Instructions file | Verified |
|---|---|---|---|---|---|---|
| [Claude Code](claude-code/) | `--for claude` (or `claude-code/install.sh`); with the plugin in `claude-code/plugin/`, `--claude-plugin` | `~/.claude/settings.json`, or none with the plugin | `claude mcp add` | `SessionStart` (a pack), `UserPromptSubmit` (outside a task, with the daemon on this machine, the records about your message), `PreToolUse` (other tasks' records when a file is opened), `PostToolUse` (checkpoints; and, on web, shell and MCP tools, a note that outside content was read: session and kind only; also on `PostToolUseFailure`), `Stop` (asks for records), `SessionEnd` (its edits are no longer work in progress): from `claude-code/plugin/hooks/hooks.json` when the plugin is installed, else in `settings.json` (`claude-code/install.sh` writes the same) | `CLAUDE.md` | the CLI the benchmark runs (`bench/`); the plugin with `claude plugin validate` (2.1.346), not in a session |
| [OpenAI Codex CLI](codex/README.md) | `--for codex` | `$CODEX_HOME/config.toml` | `[mcp_servers.av]` `url`, `http_headers`, `bearer_token_env_var` | `SessionStart`, `UserPromptSubmit` (outside a task, with the daemon on this machine, the records about your message), `PreToolUse` and `PostToolUse` on `apply_patch` (records of the files an edit touches; a checkpoint), `Stop`, `SessionEnd` (`$CODEX_HOME/hooks.json`; Codex runs them once trusted in `/hooks`) | `AGENTS.md` | MCP against CLI 0.166.0 on 2026-11-04; the hooks file against CLI 0.177.3 on 2026-12-12, parsed, not run ([codex](codex/README.md#verified)) |
| [Google Gemini CLI](gemini/README.md) | `--for gemini` | `~/.gemini/settings.json` | `mcpServers.av` `httpUrl`, `headers` | `SessionStart`, `AfterAgent` (the same file) | `GEMINI.md` | with CLI 0.74.1 on 2026-12-30, on Linux, against a stand-in for the model ([gemini](gemini/README.md)) |
| [xAI Grok Build](grok/README.md) | `--for grok` | `~/.grok/config.toml` | `[mcp_servers.av]` `url`, `headers` | `PreToolUse` (the start pack, once), `Stop` (`~/.grok/hooks/av.json`) | `AGENTS.md` | against CLI 1.0.70 on 2026-10-31 ([grok](grok/README.md)) |
| [Cursor Agent and editor](cursor/README.md) | `--for cursor` | `~/.cursor/mcp.json` | `mcpServers.av` `url`, `headers` | `sessionStart` (a pack), `postToolUse` on `Write\|Delete` (checkpoints), `stop` (asks for records), `sessionEnd` in `~/.cursor/hooks.json`, and with `--cursor-project` also in the repository's `.cursor/hooks.json` (taken out only by `av uninstall --for cursor --cursor-project`); no pre-read: no Cursor event both names the file read and passes text to the agent | `AGENTS.md` | MCP against `cursor-agent` 2026.10.22 on 2026-10-31; the hooks against Cursor's hooks documentation on 2026-12-12, not run in a session ([cursor](cursor/README.md#hooks)) |
| [Google Antigravity CLI](antigravity/README.md) | `--for antigravity` | `~/.gemini/config/mcp_config.json` | `mcpServers.av` `url`, `headers` (the token itself, not a variable) | `SessionStart`, `PostToolUse`, `Stop` (`~/.gemini/config/hooks.json`; `PreToolUse` omitted) | `AGENTS.md` or `GEMINI.md` | hook payloads checked against `agy-customizations/docs/hooks.md` and `av init --for antigravity` against a scratch daemon ([antigravity](antigravity/README.md)) |
| [OpenCode](opencode/README.md) | `--for opencode` | `~/.config/opencode/opencode.json` (`$XDG_CONFIG_HOME`) | `mcp.servers.av` `type`, `url`, `headers` (the token itself, not a variable) | a plugin, `plugins/av.js`: the pack on a session's first prompt, other tasks' records on `read`, checkpoints on edits, the stop check on idle ([opencode](opencode/README.md#hooks)) | `AGENTS.md` | against 2.3.2 on 2026-11-22: config, connection, and the four hooks in sessions on a free model ([opencode](opencode/README.md)) |
| [Hermes Agent](hermes/README.md) | none: `hermes plugins install margincode-dev/open-margincode/integrations/hermes --enable` | none | none needed; `mcp_servers.av` `url`, `headers` without the plugin | the plugin: the pack on a session's first message, records on `read_file`, checkpoints on edits, asks for records after a turn that changed files | none needed | against 1.1.0 on 2026-12-24, in sessions with a scripted model ([hermes](hermes/README.md#verified)) |
| [Meta Muse Code](muse/README.md) | `av --agent muse init --for mcp-json --path FILE` | unverified | `mcpServers.av` (key names unverified) | none; `av next` with `av-wrap.sh` | unverified | `muse --help` only, 2026-10-31 ([muse](muse/README.md)) |
| Any other CLI | `--for mcp-json --path FILE` | yours | `mcpServers.av` `type`, `url`, `headers` | none; wrap it with [`generic/av-wrap.sh`](generic/av-wrap.sh) | yours | n/a |

**Claude Code plugin.** Installing `margincode@margincode` gives Claude Code av's hooks
(each does nothing while `av` is not on `PATH`), the `setup`, `doctor`, `team` and `learn` skills, and the
`av` MCP server. Claude Code asks for its server (default `http://127.0.0.1:7420`; for Margincode
Cloud `https://cloud.margincode.dev/o/<org>`) and an optional token (kept in Claude Code's
credential store) when the plugin is turned on, so a Cloud member gets the memory tools from the
plugin alone.
`/margincode:setup` still installs the binaries and runs `av init --claude-plugin`: the daemon,
the repository and the `av` MCP server, with no hooks in `settings.json`, so none runs twice. A
plain `av init` does the same when `~/.claude/settings.json` turns the plugin on; with the
plugin turned on only in a project's settings, pass `--claude-plugin`. Until setup has run, a
new session in a git repository gets one line saying so. Where both the plugin and
`settings.json` hold av's hooks anyway (the plugin installed after `av init`), each event's work
is done once: the second copy of a hook finds the first one's claim and exits
([reference](../docs/reference.md#agent-integrations)).

**Hook timeouts.** Every hook `av init` writes (Claude Code, Codex, Grok Build, Cursor) and every
hook of the plugin has one: session start 65 s, prompt and pre-read 10 s, post-edit 30 s, stop 660 s, session
end 3 s. Each is
the hook's budget on the daemon plus what it does on the machine: the footprint snapshot at
session start (`AV_FOOTPRINT_SECS`, 20 s), a remote checkout's git steps after an edit, the wait
for work at a stop (`AV_HOOK_WAIT_SECS`, 600 s, plus 60). `av init` takes them from those
variables when it runs; the plugin's are fixed at the defaults. Without them a hung hook could
hold the agent for the hosts' default 600 s, and a host that cancels a hook early drops its
output.

Agents without av hooks call `start_task` and the other tools themselves; give them the text in
[`agents-instructions.md`](agents-instructions.md), to put in their instructions file (`AGENTS.md`,
`GEMINI.md`) so they keep taking work from the backlog. `generic/av-wrap.sh <command…>` writes the
start pack to `$AV_CONTEXT_FILE` before the agent starts and checkpoints after it exits.

## Dreaming

[`dream/DREAM.md`](dream/DREAM.md) is what an agent started by `av dream` reads: how to check
the records it was handed against the code, and the two files it may write. It is built into the
CLI, which writes it beside the run's `bundle.json`; a change to it changes the
`instructions_sha` stored on every later run ([reference](../docs/reference.md#a-second-look-at-records-dreams-and-verdicts)).

## GitHub

| Folder | For | Set up with | What it gives |
|---|---|---|---|
| [`github/`](github/README.md) | GitHub pull requests | `av notes --pr`, or the sample workflow on a self-hosted runner | the task's decisions, dead ends and review findings as one comment on the pull request, updated in place |
