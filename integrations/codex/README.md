# OpenAI Codex CLI

`av init --for codex` (in the git repository to add) writes the `av` MCP server into `$CODEX_HOME/config.toml` (default `~/.codex/config.toml`)
and av's hooks into `$CODEX_HOME/hooks.json` ([Hooks](#hooks)),
keeping the rest of the file and the previous version as `*.bak`:

```toml
[mcp_servers.av]
url = "http://localhost:7420/mcp"
http_headers = { X-Av-Agent = "codex" }
bearer_token_env_var = "AV_TOKEN"   # only when the daemon has a token
```

MCP over streamable HTTP; the token comes from the environment variable `bearer_token_env_var`
names. After `av login` or `av start` no such variable is set, so `http_headers` then holds
`Authorization = "Bearer <the login's token>"` in its place and only you can read the file. Codex introduces itself as `codex-mcp-client`, so the
`X-Av-Agent` header is what makes it route, own tasks and review as `codex`.

Put the instructions from [`../agents-instructions.md`](../agents-instructions.md) into
`AGENTS.md`. Codex reads `AGENTS.md`; in one `codex exec` check the model had not seen the MCP
server's own instructions, so for Codex the file is not optional.

## Hooks

`av init --for codex` also merges six hooks into `hooks.json` beside that `config.toml`
(`$CODEX_HOME/hooks.json`), keeping other tools' hooks and the file as it was before av as
`hooks.json.bak` (written once, never over an existing one):

| Event | Matcher | `av hook` | What the agent gets |
|---|---|---|---|
| `SessionStart` | (all) | `session-start` | the start pack, printed as plain text, which Codex adds to the model's context |
| `UserPromptSubmit` | (all) | `prompt` | outside a task, what was recorded about the message you sent (`additionalContext`); nothing when no record is about it, or when the daemon is on another machine |
| `PreToolUse` | `apply_patch` | `pre-read` | what other tasks recorded about each file the patch adds, updates or deletes (`additionalContext`) |
| `PostToolUse` | `apply_patch` | `post-edit` | a checkpoint; notices about other tasks changing the same files (`additionalContext`) |
| `Stop` | (all) | `stop` | the stop check: `{"decision": "block", "reason": ...}` asks for records, or hands it the next task |
| `SessionEnd` | (all) | `session-end` | nothing: it tells `av` that the session ended, so that the next one is not told of its edits as another agent's. Codex before 0.166.0 may not have the event |

Each command is `command -v av >/dev/null 2>&1 && av hook NAME; exit 0`, after an
`export PATH="$PATH":'<directory of av>';` for a Codex started without it (Codex runs it with
`$SHELL -lc`), and `commandWindows` is `where av >nul 2>&1 && av hook NAME || exit /b 0` (run with
`cmd /C`), so a machine without `av` gets nothing and no error. Each has a timeout:
`SessionStart` 65 s, `UserPromptSubmit` and `PreToolUse` 10 s, `PostToolUse` 30 s, `SessionEnd` 3 s (the most Codex allows), and `Stop` `AV_HOOK_WAIT_SECS` + 60 s
(660 s by default), because it may wait for work (the reasons are in
[`../README.md`](../README.md), "Hook timeouts").

**Trust.** Codex runs a hook in `hooks.json` only after you review and trust it: type `/hooks` in
the Codex TUI. `av init` says so. Codex identifies a hook by its place in the file and a hash of
its definition. A second `av init` writes the same bytes and keeps the trust while av's entries
are the last of each event, as `av init` leaves them; after another tool adds a hook behind them,
the next `av init` moves av's to the end again and Codex asks for a new review, as it does when
av's commands change.

**Reads are not covered.** Codex reads files through its shell tool (`tool_name` `Bash`, with a
free-form `command` such as `sed -n 1,80p src/app.rs`), so there is no path to look up. The
`PreToolUse` hook matches `apply_patch` only: the records reach Codex when it is about to edit a
file, not when it first reads it. Claude Code gets them on a read too.

**What `av hook` reads.** Codex's payloads carry the fields Claude Code's do (`session_id`, `cwd`,
`hook_event_name`, `source` on `SessionStart`, `stop_hook_active` on `Stop`, `tool_name`,
`tool_input`). An `apply_patch` call has no `tool_input.file_path`: its `tool_input.command` is the
patch text, and `av hook` takes the paths from its `*** Update File:`, `*** Add File:` and
`*** Delete File:` lines, relative to `cwd` or absolute (`hook::patch_paths`). The first one also
finds the task, so a session that a Stop hook handed a task in another workspace checkpoints that
one. The hooks run unnamed, as Claude Code's do: the Stop hook asks for work as the task's owner.

**Records.** Codex's default sandbox (`workspace-write`) gives the shell no network, this computer's
own addresses included, so `av record` fails there. The start pack and the Stop hook ask for the MCP
tool `record` in Codex, which runs outside the sandbox.

Codex also has `[hooks]` in `config.toml`; av writes only `hooks.json` (Codex warns when one config
folder has both). It also runs the program in `notify = [...]` after each turn, which av does not use.

`av uninstall --for codex` takes out av's hook entries and the MCP server, and leaves the rest of
both files.

Without the hooks (not trusted yet, or another client) the agent calls the tools itself. To get the
start pack as a file before the agent starts and a checkpoint after it exits, run it under
`integrations/generic/av-wrap.sh codex`.

## Verified

The hooks, against Codex CLI 0.177.3 (`npm install -g @openai/codex`, into a temporary prefix,
no account) on 2026-12-12:

- `av init --for codex` wrote the file into a scratch `CODEX_HOME` that already held two hooks of
  another tool; a second run left it byte for byte the same.
- `codex app-server`'s `hooks/list` request read it with no warnings and no errors: the other
  tool's two hooks and av's four, with their events, the `apply_patch` matchers, the timeouts
  (600 s by default, 660 s for `Stop`), source `user` and trust status `untrusted`.
- Not verified: a session that runs the hooks. That needs a model (`codex exec` with a stub
  provider was not run here) and trusting the hooks. The payload fields and the answers Codex
  accepts are taken from Codex's source (`openai/codex`, `main` on 2026-12-12):
  `codex-rs/hooks/src/schema.rs` (the input structs; the output structs refuse unknown fields, so
  av's answers carry only `hookSpecificOutput.hookEventName` and `additionalContext`, or
  `decision` and `reason`), `codex-rs/hooks/src/events/session_start.rs` (plain stdout becomes
  model context), `codex-rs/core/src/tools/hook_names.rs` (`apply_patch` and `Bash` are the tool
  names) and `codex-rs/core/src/tools/handlers/apply_patch.rs` (`tool_input` is
  `{"command": <patch>}`). The fixtures in `crates/margincode-cli/src/hook.rs` and
  `tests/cli.rs` follow those structs.
- [claude-mem](https://github.com/thedotmack/claude-mem) 17.3.7 (Apache-2.0), whose Codex hooks
  file was the reference for the shape (`matcher`, `hooks`, `type: command`, `timeout`,
  `commandWindows`); nothing was copied from it.

The MCP server, against Codex CLI 0.166.0 (`npm install -g @openai/codex@0.166.0`, release
`rust-v0.166.0`) on 2026-11-04, in a container, with a logging stub MCP server at the URL above:

- `codex mcp get av --json` parsed the file as `streamable_http` with the URL, the header and
  `bearer_token_env_var = "AV_TOKEN"`.
- In a `codex exec` session (on DeepSeek through a custom model provider) Codex sent `initialize`
  with `Authorization: Bearer <AV_TOKEN>` and `X-Av-Agent: codex`, clientInfo
  `codex-mcp-client`, then `tools/list`.
- It followed an instruction in `AGENTS.md`; asked for a word given only in the server's
  `instructions`, it had none.
- `notify` ran after the turn; the untrusted `hooks.json` did not.

The MCP writer and its tests are in `crates/margincode-cli/src/agents.rs`, the hooks writer
(`install_codex_hooks`) and its tests in `crates/margincode-cli/src/local.rs`; the contract test
`agents_wired_by_init_can_start_record_checkpoint_and_submit` (`crates/margincode-cli/tests/cli.rs`)
reads the file as Codex does and works a task through the real daemon.
